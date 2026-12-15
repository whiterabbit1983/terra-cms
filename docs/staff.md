# Staff administration

Manager accounts and their staff settings are independent of public visitor accounts. All commands below are authenticated POST requests to /admin/staff with the manager CSRF token.

## 211 · Store private manager profiles with optimistic editing

Use Profile for your own display name, department and bio. Administrators may open another profile under Users. Read before saving; the current token is required. Profile fields are not authentication factors. Revocation clears the profile.

## 212 · Add staff names, job titles and public library avatars

Profile owners and administrators can select an existing media ID, or clear the avatar. It is a public file, not a private portrait store. Deleting the image does not rewrite profiles.

## 213 · Organize non-administrator managers in nested staff groups

Users → Staff groups. One assignment per account, up to 128 groups and eight levels. Remove only empty leaves. Commands carry a directory snapshot token and are administrator-only. This is separate from visitor memberships and page resource groups.

## 214 · Enforce inherited staff group restrictions on manager requests

Group restrictions are cumulative denials, never a new role. A child cannot undo an ancestor denial. Gates: upload (library uploads), files (public file manager), editorial (shared workflow including calendar). Existing sessions re-evaluate them per request. Public reads, role scope and visitor rules are unchanged.

<!-- next -->
