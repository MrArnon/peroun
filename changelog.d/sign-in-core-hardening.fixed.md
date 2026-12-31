- A sign-in code written into a terminal tab is no longer kept in Peroun's own read of the tab's
  output.
- A terminal tab signed in elsewhere is stopped only after its login has had time to finish.
- Asking twice for the same sign-in opens one terminal tab, for connections and for MCP servers.
- A hidden sign-in runs one status check at a time and counts its waits from each answer; a
  login that ends during a check that read signed out is checked once more.
