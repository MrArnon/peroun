- When a session starts in a folder that is not in a git repository, Peroun now runs `git init`
  there first and the chat says so. This is on by default. Your git settings decide the default
  branch, and nothing is added or committed.
- It never touches your home folder, the top of a drive, temporary folders, or the operating
  system's own folders such as `/usr`, `/etc`, `/Library` and `/Applications` or the system and
  program files folders, nor any folder that contains one of them. When git is missing or fails,
  the session starts as usual and the chat says why.
- To turn it off, clear Settings → Sessions → "Create a git repository when a folder has none".
