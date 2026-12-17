"""Read the Canoa task graph and print assignments. Never runs task commands."""
import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def validate(plan, state):
    tasks = {}
    for task in plan["tasks"]:
        name = task["id"]
        require(name and name not in tasks, f"Duplicate or empty ID {name}")
        require(task["repo"] in plan["baseline"], f"{name} has no baseline")
        for key in ("read", "scope", "steps", "accept", "locks", "checks"):
            items = task[key]
            require(isinstance(items, list) and items and all(items), f"{name} invalid {key}")
        require(set(task["checks"]) <= plan["checks"].keys(), f"{name} unknown checks")
        tasks[name] = task
    # Removing satisfied vertices also detects cycles in an unsorted plan.
    remaining = set(tasks)
    while remaining:
        ready = set()
        for name in remaining:
            deps = tasks[name]["depends_on"]
            require(len(deps) == len(set(deps)), f"{name} duplicate prerequisite")
            require(set(deps) <= tasks.keys(), f"{name} unknown prerequisite")
            if remaining.isdisjoint(deps):
                ready.add(name)
        require(ready, f"Dependency cycle affecting {sorted(remaining)}")
        remaining -= ready
    require(isinstance(state, dict) and set(state) <= {"done", "active"}, "Invalid state keys")
    done, active = state.get("done", {}), state.get("active", {})
    for group in (done, active):
        require(isinstance(group, dict), "Expected ID to evidence or assignee mapping")
        for name, value in group.items():
            require(name in tasks and isinstance(value, str) and value.strip(), f"Invalid state for {name}")
            missing = set(tasks[name]["depends_on"]) - done.keys()
            require(not missing, f"{name} missing integrated work {sorted(missing)}")
    require(done.keys().isdisjoint(active), "Task both active and done")
    busy = set()
    for name in active:
        locks = set(tasks[name]["locks"])
        require(busy.isdisjoint(locks), f"{name} conflicts on {sorted(busy & locks)}")
        busy.update(locks)
    return tasks, done, active, busy


def show_card(task, plan, standalone=False):
    name = task["id"]
    print(f"### {name} · {task['title']}\n")
    print("- Repository **" + task["repo"] + "**")
    print("- Prerequisites **" + (", ".join(task["depends_on"]) or "None") + "**")
    print("- Reserve **" + ", ".join(task["locks"]) + "**")
    print("- Read " + " · ".join(task["read"]))
    scope = [p for s in task["scope"] for p in (plan["core"] if s == "CORE" else [s])]
    print("- Work area " + ", ".join(f"`{s}`" for s in scope) + "\n")
    for i, step in enumerate(task["steps"], 1):
        print(f"{i}. {step}")
    print("\n**Acceptance**\n")
    mark = "x" if task.get("acceptance_met", False) else " "
    for item in task["accept"]:
        print(f"- [{mark}] " + item)
    if task.get("progress"):
        print("\nProgress · " + task["progress"])
    if standalone:
        print("\n**Verification from the assigned repository**")
        for check in task["checks"]:
            print()
            for line in plan["checks"][check]:
                print("- " + line)
    else:
        print("\nVerification · " + ", ".join(task["checks"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["check", "ready", "batch", "prompt", "render"])
    parser.add_argument("id", nargs="?")
    parser.add_argument("--state", type=Path)
    args = parser.parse_args()
    plan = read(HERE / "tasks.json")
    tasks, done, active, busy = validate(plan, read(args.state) if args.state else {})
    require((args.action == "prompt") == bool(args.id), "Only prompt requires a task ID")
    if args.action == "check":
        print(f"{len(tasks)} tasks, {len(done)} integrated, {len(active)} active. Graph and state valid.")
    elif args.action == "render":
        print("# Canoa implementation tasks\n")
        print("Generated from [tasks.json](tasks.json). See the [execution guide](README.md) for assignments. "
              "Each card inherits the following rules. Checkboxes describe acceptance criteria.\n")
        for rule in plan["policy"]:
            print("- " + rule)
        print("\n## Verification profiles\n")
        for label, lines in plan["checks"].items():
            print(f"### {label}\n")
            for line in lines:
                print("- " + (f"`{line}`" if line[0].islower() else line))
            print()
        for phase in dict.fromkeys(t["phase"] for t in tasks.values()):
            if phase != plan["tasks"][0]["phase"]:
                print()
            print(f"## {phase}")
            for task in tasks.values():
                if task["phase"] == phase:
                    print()
                    show_card(task, plan)
    elif args.action == "prompt":
        require(args.id in tasks, "Unknown task ID")
        task = tasks[args.id]
        print("Plan baseline", plan["baseline"][task["repo"]])
        missing = set(task["depends_on"]) - done.keys()
        occupied = {n for n in active if n != args.id and not set(tasks[n]["locks"]).isdisjoint(task["locks"])}
        if missing or occupied or args.id in done:
            print("PREVIEW ONLY. Do not start. Missing:", sorted(missing), "Conflicts:", sorted(occupied),
                  "Already integrated:", args.id in done)
        if args.id in active:
            print("Assigned to", active[args.id])
        for dep in task["depends_on"]:
            if dep in done:
                print(dep, done[dep])
        print()
        for rule in plan["policy"]:
            print("- " + rule)
        print()
        show_card(task, plan, True)
    else:
        for name, task in tasks.items():
            if name in done or name in active or not set(task["depends_on"]) <= done.keys():
                continue
            if busy.isdisjoint(task["locks"]):
                print(name, task["repo"], task["title"], "[" + ", ".join(task["locks"]) + "]")
                if args.action == "batch":
                    busy.update(task["locks"])


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, TypeError, AttributeError) as error:
        raise SystemExit(f"Invalid plan or state: {error}") from None
