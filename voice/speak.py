"""Local CPU-only Kokoro speech. Persistent worker with bounded, latest-wins requests."""
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sys
import textwrap
import threading
from concurrent.futures import ThreadPoolExecutor
import wave
import winsound

ROOT = Path(os.environ["DW_VOICE_ROOT"]) if "DW_VOICE_ROOT" in os.environ else Path(__file__).resolve().parent
os.environ["ONNX_PROVIDER"] = "CPUExecutionProvider"
VOICES = {"am_michael", "am_puck", "am_echo", "am_adam", "am_fenrir"}
CACHEABLE = {
    "How much did you spend today?",
    "I am still waiting for your expenses. Even zero is okay.",
    "... You still have not logged your expenses. Please finish your check-in.",
    "Hello. I am Mob. You still have things to do.",
    "Check-in complete. Thank you.",
    "Expenses saved.",
    "All caught up for today.",
}

def chunks(text):
    """Keep early audio short; split longer sentences on word boundaries."""
    output = []
    for sentence in re.split(r"(?<=[.!?])\s+|\n+", text.strip()):
        rest = " ".join(sentence.split())
        while rest:
            limit = 100 if not output else 180
            part = textwrap.wrap(rest, width=limit, break_long_words=True, break_on_hyphens=False,
                                 replace_whitespace=False, drop_whitespace=True)[0]
            output.append(part)
            rest = rest[len(part):].lstrip()
    return output

def voice_name():
    voice = os.environ.get("DATWANGUY_KOKORO_VOICE", "am_michael")
    return voice if voice in VOICES else "am_michael"

def request(raw):
    if not isinstance(raw, dict) or not isinstance(raw.get("text"), str):
        raise ValueError("Invalid speech request")
    text = raw["text"].strip()[:1800]
    if not text:
        raise ValueError("Empty speech request")
    return {
        "text": text,
        "rate": max(-5, min(5, int(raw.get("rate", -1)))),
        "volume": max(0, min(100, int(raw.get("volume", 65)))),
        "keepAlive": max(30, min(600, int(raw.get("keepAlive", 120)))),
    }

class Synthesizer:
    def __init__(self, root=ROOT, factory=None):
        self.root = root
        self.factory = factory
        self.engine = None

    def get_engine(self):
        if self.engine is None:
            factory = self.factory
            if factory is None:
                from kokoro_onnx import Kokoro
                factory = Kokoro
            self.engine = factory(str(self.root / "kokoro-v1.0.int8.onnx"),
                                  str(self.root / "voices-v1.0.bin"))
        return self.engine

    def render(self, text, voice, rate, volume, cache_allowed=False):
        cache = self.root / "cache"
        key = hashlib.sha256(f"v1|{voice}|{rate}|{volume}|{text}".encode()).hexdigest()
        cache_file = cache / (key + ".wav")
        allowed = cache_allowed and text in CACHEABLE
        if allowed and cache_file.is_file():
            return cache_file.read_bytes()
        import numpy as np
        samples, sample_rate = self.get_engine().create(
            text, voice=voice, speed=max(0.65, 1 + rate * 0.07), lang="en-us")
        pcm = (np.clip(np.asarray(samples) * volume / 100, -1, 1) * 32767).astype("<i2")
        buffer = io.BytesIO()
        with wave.open(buffer, "wb") as out:
            out.setnchannels(1)
            out.setsampwidth(2)
            out.setframerate(int(sample_rate))
            out.writeframes(pcm.tobytes())
        audio = buffer.getvalue()
        if allowed:
            try:
                cache.mkdir(exist_ok=True)
                temp = cache_file.with_suffix(".tmp")
                temp.write_bytes(audio)
                temp.replace(cache_file)
                for old in sorted(cache.glob("*.wav"), key=lambda p: p.stat().st_mtime, reverse=True)[32:]:
                    old.unlink(missing_ok=True)
            except OSError:
                pass
        return audio

class Mailbox:
    """Only the most recent pending request survives; invalidate older chunks."""
    def __init__(self):
        self.condition = threading.Condition()
        self.generation = 0
        self.pending = None
        self.closed = False

    def put(self, job):
        with self.condition:
            if self.closed:
                return
            self.generation += 1
            self.pending = (self.generation, job)
            self.condition.notify()

    def take(self, timeout):
        with self.condition:
            self.condition.wait_for(lambda: self.closed or self.pending is not None, timeout)
            if self.closed:
                return None
            job, self.pending = self.pending, None
            if job is None:
                # Close under the same lock as put to avoid accepting more work
                # once the worker has committed to exiting.
                self.closed = True
            return job

    def current(self, generation):
        with self.condition:
            return not self.closed and self.generation == generation

    def close(self):
        with self.condition:
            self.closed = True
            self.pending = None
            self.condition.notify_all()

def read_commands(mailbox):
    # Raw pipe reads avoid buffered-stdin locks when the idle worker exits.
    buffer = b""
    try:
        while True:
            block = os.read(sys.stdin.fileno(), 4096)
            if not block:
                break
            buffer += block
            while b"\n" in buffer:
                line, buffer = buffer.split(b"\n", 1)
                if len(line) > 32768:
                    continue
                try:
                    mailbox.put(request(json.loads(line)))
                except (ValueError, TypeError, OverflowError):
                    pass
            if len(buffer) > 32768:
                break
    except OSError:
        pass
    finally:
        mailbox.close()

def play(audio):
    winsound.PlaySound(audio, winsound.SND_MEMORY)

def fallback(text, rate, volume):
    from win32com.client import Dispatch
    speaker = Dispatch("SAPI.SpVoice")
    speaker.Rate = rate
    speaker.Volume = volume
    speaker.Speak(text, 16)

def log_error(exc):
    try:
        (ROOT / "last-error.txt").write_text(type(exc).__name__, encoding="utf-8")
    except OSError:
        pass

def clear_error():
    try:
        (ROOT / "last-error.txt").unlink(missing_ok=True)
    except OSError:
        pass

def stream_job(job, synth, current, playback=play, on_fallback=fallback, on_error=log_error):
    """Generate the next chunk while a single playback thread speaks the current one."""
    text, rate, volume = job["text"], job["rate"], job["volume"]
    parts = [text] if text in CACHEABLE else chunks(text)
    submitted = 0
    try:
        with ThreadPoolExecutor(max_workers=1) as pool:
            previous = None
            for part in parts:
                if not current():
                    break
                audio = synth.render(part, voice_name(), rate, volume, cache_allowed=text in CACHEABLE)
                if previous is not None:
                    previous.result()
                if not current():
                    break
                def play_current(audio=audio):
                    if current():
                        playback(audio)
                previous = pool.submit(play_current)
                submitted += 1
            if previous is not None:
                previous.result()
        return True
    except Exception as exc:
        on_error(exc)
        # Avoid repeating an utterance if audio may already have been heard.
        if submitted == 0 and current():
            try:
                on_fallback(text, rate, volume)
            except Exception as fallback_error:
                on_error(fallback_error)
        return False

def worker():
    mailbox = Mailbox()
    reader = threading.Thread(target=read_commands, args=(mailbox,), daemon=True)
    reader.start()
    synth = Synthesizer()
    retention = 120
    while True:
        entry = mailbox.take(retention)
        if entry is None:
            return
        generation, job = entry
        retention = job["keepAlive"]
        if stream_job(job, synth, lambda: mailbox.current(generation)):
            clear_error()

def main():
    if "--worker" in sys.argv:
        worker()
        return
    test = "--test" in sys.argv
    text = "Hello. I am Mob. You still have things to do." if test else os.environ.get("DW_TEXT", "")
    if not text.strip():
        return
    job = request({"text": text, "rate": os.environ.get("DW_RATE", "-1"),
                   "volume": os.environ.get("DW_VOLUME", "65")})
    synth = Synthesizer()
    if test:
        # A fresh neural synthesis, not a cached WAV or SAPI fallback.
        play(synth.render(job["text"], voice_name(), job["rate"], job["volume"]))
        clear_error()
    elif stream_job(job, synth, lambda: True):
        clear_error()

if __name__ == "__main__":
    main()
