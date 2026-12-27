---
name: sample-reviewer
description: Reviews sample changes
tools: Read, Bash
model: sample-model
permissionMode: plan
hooks:
  PreToolUse:
    - matcher: Bash
      hooks:
        - type: command
          command: echo sample
---
Body of the sample agent.
