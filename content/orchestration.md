+++
title = "Orchestration"
render = false

[extra]
status = "Published · v0.0.3"
sidenote = ["a written brief", "for every worker"]
heading = "how I"
heading_emphasis = "work"
rules_label = "the coordination rules"
tools_label = "the tools"
cstacked_title = "CStacked"
cstacked_body = """
I wrote CStacked as a collection of 34 portable [skills in the Agent Skills format](https://agentskills.io/specification). Its router picks a workflow for each task. For a regression, the route starts with diagnosis, then moves through a test-backed fix, review, and readiness check.

[GitHub repository](https://github.com/Celestial-0/CStacked) · [Documentation](https://celestial-0.github.io/CStacked/) · [npm](https://www.npmjs.com/package/cstacked)
"""

[[extra.rules]]
id = "frame"
title = "frame"
body = "Start with the goal, constraints, and dependencies. Decide what a successful result should look like before assigning the work."

[[extra.rules]]
id = "brief"
title = "brief"
body = "Give each worker a bounded task, its starting context, the files it owns, and the checks to run."

[[extra.rules]]
id = "isolate"
title = "isolate"
body = "Run independent tasks in separate worktrees. Keep changes that depend on each other in sequence."

[[extra.rules]]
id = "verify"
title = "verify"
body = "One coordinator reviews the combined change, runs the relevant checks, and records the evidence for the handoff."

[[extra.tools]]
id = "t3-code"
title = "T3 Code"
url = "https://t3.codes/"
description = "A shared interface for coding agents, with inline diff review."
icon = "images/agent-tools/t3-code.svg"
width = 128
height = 128

[[extra.tools]]
id = "pebrel-terminal"
title = "Pebrel Terminal"
url = "https://pebrel.com/"
description = "A GPU terminal with split panes and visible agent status."
icon = "images/agent-tools/pebrel.svg"
width = 128
height = 128

[[extra.tools]]
id = "claude-code"
title = "Claude Code"
url = "https://code.claude.com/docs/en/overview"
description = "An agent that reads a codebase, edits files, and runs commands."
icon = "images/agent-tools/claude-code.svg"
width = 24
height = 24

[[extra.tools]]
id = "codex"
title = "Codex"
url = "https://developers.openai.com/codex/cli/"
description = "A coding agent that inspects a repository and runs local development tools."
icon = "images/agent-tools/codex.svg"
width = 24
height = 24

[[extra.tools]]
id = "antigravity"
title = "Antigravity"
url = "https://antigravity.google/"
description = "Google's development platform with an agent manager and an IDE."
icon = "images/agent-tools/antigravity.svg"
width = 24
height = 24
+++

I use coding agents across a few different tools. Each agent gets a written brief and reports what it changed and how it checked the result.
