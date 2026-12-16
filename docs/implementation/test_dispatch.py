"""Run from this folder or use unittest discovery from the Canoa root."""
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

import dispatch


class DispatchTests(unittest.TestCase):
    def setUp(self):
        self.plan = dispatch.read(dispatch.HERE / "tasks.json")
        self.tasks = dispatch.validate(self.plan, {})[0]

    def output(self, *args, state=None):
        with tempfile.TemporaryDirectory() as temporary:
            argv = ["dispatch.py", *args]
            if state is not None:
                path = Path(temporary) / "state.json"
                path.write_text(json.dumps(state), encoding="utf-8")
                argv.extend(["--state", str(path)])
            stream = io.StringIO()
            with patch.object(sys, "argv", argv), redirect_stdout(stream):
                dispatch.main()
            return stream.getvalue()

    def test_readable_list_matches_source(self):
        self.assertEqual(self.output("render"), (dispatch.HERE / "TASKS.md").read_text(encoding="utf-8"))

    def test_initial_wave(self):
        ids = [row.split()[0] for row in self.output("batch").splitlines()]
        self.assertEqual(ids, ["M1-01", "M1-02", "M1-03", "CRM-01"])

    def test_incomplete_history(self):
        for state in [{"done": {"M2-06": "missing prerequisites"}},
                      {"active": {"unknown": "worker"}},
                      {"active": {"M1-01": "worker"}, "done": {"M1-01": "report"}},
                      {"done": {"M1-01": ""}},
                      {"done": {"M1-01": "report"}, "active": {"M2-04": "A", "M2-05": "B"}}]:
            with self.subTest(state=state), self.assertRaises(ValueError):
                dispatch.validate(self.plan, state)

    def test_invalid_graph(self):
        for dependency in ("M1-01", "M2-01", "missing-id"):
            self.tasks["M1-01"]["depends_on"] = [dependency]
            with self.assertRaises(ValueError):
                dispatch.validate(self.plan, {})

    def test_preview_and_active_locks(self):
        state = {"done": {"M1-01": "verified revision"}, "active": {"M2-04": "A"}}
        self.assertIn("PREVIEW ONLY", self.output("prompt", "CRM-05"))
        self.assertIn("PREVIEW ONLY", self.output("prompt", "M2-05", state=state))
        self.assertIn("PREVIEW ONLY", self.output("prompt", "M1-01", state=state))
        self.assertNotIn("M2-05", self.output("ready", state=state))
        self.assertIn("Assigned to A", self.output("prompt", "M2-04", state=state))

    def test_all_tasks_reachable_and_prompts_complete(self):
        state = {"done": {}}
        while len(state["done"]) < len(self.tasks):
            batch = self.output("batch", state=state).splitlines()
            self.assertTrue(batch, "No runnable task before all IDs completed")
            ids = [row.split()[0] for row in batch]
            state["active"] = {name: "worker-" + name for name in ids}
            dispatch.validate(self.plan, state)
            for name in ids:
                prompt = self.output("prompt", name, state=state)
                self.assertNotIn("PREVIEW ONLY", prompt)
                task = self.tasks[name]
                for detail in task["steps"] + task["accept"] + self.plan["policy"]:
                    self.assertIn(detail, prompt)
                for profile in task["checks"]:
                    for line in self.plan["checks"][profile]:
                        self.assertIn(line, prompt)
            state.pop("active")
            state["done"].update({name: "synthetic evidence" for name in ids})
        self.assertEqual("", self.output("ready", state=state))


if __name__ == "__main__":
    unittest.main()
