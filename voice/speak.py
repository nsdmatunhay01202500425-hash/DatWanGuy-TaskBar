"""On-demand Windows CPU speech. Never sends text over the network."""
import hashlib
import io
import os
from pathlib import Path
import sys
import wave
import winsound

ROOT = Path(__file__).resolve().parent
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

def synthesize(text, voice, rate, volume):
    cache = ROOT / "cache"
    cache_file = cache / (hashlib.sha256(f"v1|{voice}|{rate}|{volume}|{text}".encode()).hexdigest() + ".wav")
    if text in CACHEABLE and cache_file.is_file():
        return cache_file.read_bytes()
    import numpy as np
    from kokoro_onnx import Kokoro
    engine = Kokoro(str(ROOT / "kokoro-v1.0.int8.onnx"), str(ROOT / "voices-v1.0.bin"))
    samples, sample_rate = engine.create(text, voice=voice, speed=max(0.65, 1 + rate * 0.07), lang="en-us")
    pcm = (np.clip(np.asarray(samples) * volume / 100, -1, 1) * 32767).astype("<i2")
    buffer = io.BytesIO()
    with wave.open(buffer, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(int(sample_rate))
        out.writeframes(pcm.tobytes())
    audio = buffer.getvalue()
    if text in CACHEABLE:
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

def main():
    test = "--test" in sys.argv
    text = "Hello. I am Mob. You still have things to do." if test else os.environ.get("DW_TEXT", "")
    if not text.strip():
        return
    rate = max(-5, min(5, int(os.environ.get("DW_RATE", "-1"))))
    volume = max(0, min(100, int(os.environ.get("DW_VOLUME", "65"))))
    voice = os.environ.get("DATWANGUY_KOKORO_VOICE", "am_michael")
    if voice not in VOICES:
        voice = "am_michael"
    try:
        audio = synthesize(text, voice, rate, volume)
        winsound.PlaySound(audio, winsound.SND_MEMORY)
        (ROOT / "last-error.txt").unlink(missing_ok=True)
    except Exception as exc:
        if test:
            raise
        try:
            (ROOT / "last-error.txt").write_text(type(exc).__name__, encoding="utf-8")
        except OSError:
            pass
        from win32com.client import Dispatch
        speaker = Dispatch("SAPI.SpVoice")
        speaker.Rate = rate
        speaker.Volume = volume
        speaker.Speak(text, 16)  # SVSFIsNotXML: plain text only

if __name__ == "__main__":
    main()
