# Staff administration

Manager accounts and their staff settings are independent of public visitor accounts. All commands below are authenticated POST requests to /admin/staff with the manager CSRF token.

## 211 · Store private manager profiles with optimistic editing

Use Profile for your own display name, department and bio. Administrators may open another profile under Users. Read before saving; the current token is required. Profile fields are not authentication factors. Revocation clears the profile.

<!-- next -->
