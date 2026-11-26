# Project Overview

Open each project on an Overview that answers who has been active, what they did, and which workflow steps are underway. Keep the file reader in an Artifacts tab and link recorded workflow actions to their source.

## Data sources

- Merge timestamped AI-DLC audit events with local Git commits. Label the source of each entry. Show AI-DLC actors from the recorded fields and Git authors and committers from commit metadata. Mark events with no recorded actor as unattributed and keep clone filenames out of contributor identities.
- Show a contributor filter, an action filter, and a searchable timeline. Lead with workflow changes, decisions, and commits. Let users include routine tool events.
- Use the registered project folder's Git worktree. Read commits reachable from its local refs and include a detached HEAD. Use Git on PATH and report failed or unavailable Git independently of AI-DLC. Keep history local and read-only.
- Show intent statuses and link indexed artifacts or raw audit shards. Keep Overview useful for projects with only Git history or only AI-DLC outputs.
