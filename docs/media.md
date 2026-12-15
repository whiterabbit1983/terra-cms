# Image library

Images under /media are public. Organization and metadata are manager features, not visitor access controls. Use protected attachments for private material.

## 196 · Organize library navigation into nested virtual folders

Administrators create and remove empty folders through POST /admin/media. All signed-in managers can list them. Paths are case-sensitive, up to 8 levels, 256 folders and 512 bytes. No filesystem directories or page edits are involved.

## 197 · Move selected images without changing their public addresses

Select 1–50 files then choose the destination folder or root. Moves are atomic and audited. Invalid IDs roll back the batch; folders with images cannot be removed.

<!-- next -->
