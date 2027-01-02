# Security

Only the newest release gets fixes.

Report a vulnerability privately through [GitHub's report form](https://github.com/gabrielemantovani/DDLC-AfterDesk/security/advisories/new). Please do not open a public issue or post it on Discord.

Worth knowing:

- API keys are kept in Windows Credential Manager. Chat history is stored on your PC as plain files.
- What you type is sent to the model provider you choose. See [Privacy](docs/GUIDE.md#privacy).
- The releases are not code-signed. Compare the SHA-256 of a download with `SHA256SUMS.txt` on its release.
