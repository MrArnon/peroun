- MCP servers are added, removed and checked through the agent's command-line tool. Saved values
  stay in the system keychain, a server that keeps a secret in its command, address or arguments
  asks before it is stored in clear, and checks run only when you start them or turn on the
  interval. A health command whose arguments look like a secret says so before it is kept, and
  its arguments reach the panel redacted.
- A settings file Peroun cannot read is set aside as `extensions.json.corrupt-<time>` before
  anything replaces it, so the map from servers to saved values is never lost. Saved values are
  deleted only when a remove succeeds, the agent says the server does not exist, or a new add
  replaces them; a server missing from a list keeps its values.
