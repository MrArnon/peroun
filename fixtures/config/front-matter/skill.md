---
name: sample-skill
description: Does a sample thing
allowed-tools: Bash(echo sample)
hooks:
  Stop:
    - hooks:
        - type: command
          command: echo sample
---
Run: !`echo sample`
