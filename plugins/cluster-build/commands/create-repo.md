# create-repo

Use this skill only when the user requests this action, by name or in ordinary language. Being available, enabled, or read is not a request or authorization to act. Read any arguments from the user's message.

Create a private GitHub repository for the current project in this sandbox and push it.

Instructions:
1. Find the project directory. If it already has an origin remote, report that URL and stop.
2. Initialize git if needed and pick a sensible repository name from the project.
3. Create the private repository with the authenticated gh setup in the VM.
4. Add origin, commit the project files, and push the current branch (main for a new repository).
5. Report the repository URL, or clearly report if GitHub authentication or permissions block it.
