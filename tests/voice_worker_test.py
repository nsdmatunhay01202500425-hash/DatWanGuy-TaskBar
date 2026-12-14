"""Dependency-free unit tests; no audio device, ONNX model, or Windows required."""
import importlib.util
from pathlib import Path
import sys
import threading
import types
import unittest

sys.modules.setdefault("winsound", types.SimpleNamespace(PlaySound=lambda *a: None, SND_MEMORY=4, SND_NODEFAULT=2))
spec = importlib.util.spec_from_file_location("voice_worker", Path(__file__).resolve().parents[1] / "voice" / "speak.py")
voice = importlib.util.module_from_spec(spec)
spec.loader.exec_module(voice)
voice.stage = lambda event: None  # unit tests do not write runtime status files

class VoiceTests(unittest.TestCase):
    def test_chunk_limits_and_words(self):
        text = "First sentence. " + "word " * 90 + "Last sentence."
        parts = voice.chunks(text)
        self.assertEqual(" ".join(parts), " ".join(text.split()))
        self.assertLessEqual(len(parts[0]), 100)
        self.assertTrue(all(0 < len(p) <= 180 for p in parts))

    def test_warm_engine_reuse(self):
        calls = []
        def factory(*args):
            calls.append(args)
            return object()
        engine = voice.Synthesizer(factory=factory)
        self.assertIs(engine.get_engine(), engine.get_engine())
        self.assertEqual(len(calls), 1)

    def test_latest_pending_and_idle(self):
        box = voice.Mailbox()
        box.put("old")
        first = box.take(0)[0]
        box.put("middle")
        box.put("latest")
        self.assertFalse(box.current(first))
        self.assertEqual(box.take(0)[1], "latest")
        self.assertIsNone(box.take(0))
        box.put("late")
        self.assertIsNone(box.take(0))

    def test_reader_receives_message_before_eof(self):
        ready = threading.Event()
        stop = threading.Event()
        class Pipe:
            count = 0
            def readline(self, size):
                self.count += 1
                if self.count == 1:
                    return b'{"text":"Hello."}\n'
                ready.set()
                stop.wait(2)
                return b""
        box = voice.Mailbox()
        reader = threading.Thread(target=voice.read_commands, args=(box, Pipe()))
        reader.start()
        try:
            self.assertTrue(ready.wait(2))
            self.assertEqual(box.take(0)[1]["text"], "Hello.")
        finally:
            stop.set()
            reader.join(2)
        self.assertFalse(reader.is_alive())

    def test_validation(self):
        job = voice.request({"text": " Hi ", "rate": 99, "volume": -5, "keepAlive": 0})
        self.assertEqual(job, {"text": "Hi", "rate": 5, "volume": 0, "keepAlive": 30})
        with self.assertRaises(ValueError):
            voice.request({"text": ""})

    def test_overlapping_generation(self):
        started = threading.Event()
        next_generated = threading.Event()
        spoken = []
        class Fake:
            def render(self, text, *args, **kwargs):
                if text == "Second sentence.":
                    if not started.wait(2):
                        raise AssertionError("first chunk never started")
                    next_generated.set()
                return text
        def playback(audio):
            spoken.append(audio)
            started.set()
            if audio == "First sentence." and not next_generated.wait(2):
                raise AssertionError("second chunk not generated during playback")
        ok = voice.stream_job(voice.request({"text":"First sentence. Second sentence."}),
                              Fake(), lambda: True, playback, lambda *a: None, lambda e: None)
        self.assertTrue(ok)
        self.assertEqual(spoken, ["First sentence.", "Second sentence."])

    def test_cancel_before_next_playback(self):
        started = threading.Event()
        cancelled = threading.Event()
        spoken = []
        class Fake:
            def render(self, text, *args, **kwargs):
                if text == "Second sentence.":
                    if not started.wait(2):
                        raise AssertionError("first chunk never started")
                    cancelled.set()
                return text
        def playback(audio):
            spoken.append(audio)
            started.set()
            cancelled.wait(2)
        ok = voice.stream_job(voice.request({"text":"First sentence. Second sentence."}),
                              Fake(), lambda: not cancelled.is_set(), playback, lambda *a: None, lambda e: None)
        self.assertTrue(ok)
        self.assertEqual(spoken, ["First sentence."])

    def test_fallback_only_before_first_audio(self):
        calls = []
        class Broken:
            def render(self, *args, **kwargs):
                raise RuntimeError("fake synthesis error")
        result = voice.stream_job(voice.request({"text":"Hello."}), Broken(), lambda: True,
                                  lambda a: None, lambda *a: calls.append("fallback"), lambda e: calls.append("error"))
        self.assertFalse(result)
        self.assertEqual(calls, ["error", "fallback"])

if __name__ == "__main__":
    unittest.main()
