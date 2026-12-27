- On Windows, quitting Peroun, or the agent sidecar ending, now ends the programs the agents
  started, also those an agent left behind when it exited on its own; ending agents at quit no
  longer waits for a slow lookup. When Windows does not let Peroun group them, they end as in 0.9.0.
