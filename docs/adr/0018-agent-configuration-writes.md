# 0018: Agent configuration writes

- Status: proposed
- Date: 2026-12-30

## Context and problem

Peroun writes the agent's configuration files: settings, instructions, memory, agents, commands,
skills and output styles, at the user, project and local levels. The task that builds the config
write rule writes this record: where a write may land, what is checked again at the write, which
changes ask a native confirmation, and the backups kept before each write.
