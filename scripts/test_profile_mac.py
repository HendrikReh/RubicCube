"""Protocol checks for the local Mac harness. No GUI or Apple hardware required."""
import contextlib
import io
import json
from pathlib import Path
import unittest
from unittest.mock import patch

import profile_mac as mac


class ProfileTests(unittest.TestCase):
    def test_first_launch_precedes_binary_digest(self):
        actions = []
        output = io.StringIO()
        with patch("sys.argv", ["profile_mac", "startup", "app"]), \
                patch.object(Path, "read_bytes", lambda _: actions.append("read") or b"app"), \
                patch.object(mac, "run", lambda *_: actions.append("run") or []), \
                contextlib.redirect_stdout(output):
            mac.main()
        self.assertEqual(actions, ["run", "read"] + ["run"] * 10)
        self.assertEqual(len(output.getvalue().splitlines()), 11)

    def test_nearest_rank_and_legacy_samples(self):
        row = mac.parse(["m8 frames [3, 5, 1, 4]", "m8 rebuild", "m8 write 50"])
        self.assertEqual(row["update_ms"], dict(n=4, p50=3, p95=5, p99=5, p100=5))
        self.assertEqual(row["page_rebuilds"], 1)
        self.assertEqual(row["write_us"]["p50"], 50)

    def test_reject_incomplete_or_unknown_segments(self):
        for key in ["version", "dropped", "failed_writes"]:
            data = dict(version=1, dropped=0, failed_writes=0, update_ms=[1])
            data[key] += 1
            with self.assertRaises(ValueError):
                mac.parse(["rubic-profile " + json.dumps(data)])

    def test_idle_uses_real_sleep_and_rechecks_input(self):
        script = mac.steps("idle")
        self.assertIn('sleep 20\nlog idle\npress "Scores"\nlog interactive', script)
        self.assertNotIn("turns", script)

    def test_extended_trace_repeats_only_manual_and_playback(self):
        for count in (1, 3, 10):
            trace = mac.steps("trace", count)
            self.assertEqual(trace.count("log manual"), count)
            self.assertEqual(trace.count("log playback"), count)
            self.assertEqual(trace.count("log scores"), 1)
        self.assertEqual(mac.steps("trace"), mac.steps("trace", 3))

    def test_incomplete_workloads_fail(self):
        for label, line in [("manual", " moves 79 solved false"),
                            ("begin", " moves 80 solved true"), ("churn", "")]:
            with self.assertRaises(RuntimeError):
                mac.validate_activity("stop" if label == "begin" else "trace",
                                      label, line, {"page_rebuilds": 19})

    def test_rates_discard_boundary_samples(self):
        rows = [(0, 0, 0, 0, 0), (1, 1, 2**20, 2**21, 0),
                (3, 1.04, 2**20, 2**21, 4000000), (4, 10, 0, 0, 80000000)]
        rates = mac.resources(rows)
        self.assertEqual(rates["cpu_pct"]["p95"], 2)
        self.assertEqual(rates["energy_mw"]["p95"], 2)
        self.assertEqual(rates["footprint_mib"]["p95"], 2)
