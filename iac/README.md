# IaC

Terraform for the public site **https://exiled.denilsonlehner.com** (the
contact URL in the app's User-Agent). Same layout as `household/iac`:
environment → region → component, applied only by HCP Terraform
(organization `denilson-lehner-portfolio`, workspace `exiled-production`,
auto-apply on merge to `main`). Never run `terraform apply` locally.

```
iac/
├── modules/website/          # wraps the registry website/aws module (~> 1.0)
└── production/
    ├── version.tf            # providers + HCP Terraform cloud block
    ├── variables.tf          # production values (hostname, OIDC subject)
    └── us-east-1/
        ├── provider.tf       # region + default_tags
        └── site/
            ├── website.tf    # S3 bucket + CloudFront + Lambda@Edge + Route 53 alias
            └── deploy-role.tf # GitHub OIDC role for site-deploy.yml and release.yml
```

The hosted zone `denilsonlehner.com` and its certificate
(`*.denilsonlehner.com`, one level only) and the GitHub OIDC provider come
from `core-infra-aws`.

## Resources

| Resource | Name |
| -------- | ---- |
| Deployment bucket (public read, from the registry module) | `us-east-1-exiled.denilsonlehner.com` |
| CloudFront distribution | alias `exiled.denilsonlehner.com`, `PriceClass_100` |
| Lambda@Edge | `exiled-edge-request-production`, `exiled-edge-response-production` (code in [`../edge/`](../edge/)) |
| Deploy role | `us-east-1-exiled-site-deploy-production`: trusts only `main` and tags `v*` of this repository (immutable OIDC subjects); S3 list/put/delete on the deployment bucket, invalidate/update this distribution, publish the two edge functions |

## Deploy

[`.github/workflows/site-deploy.yml`](../.github/workflows/site-deploy.yml)
runs on every push to `main` that touches `site/`, `edge/` or the workflow
(or manually from `main`): `npm ci && npm run build` in `site/`, publishes
and associates the edge handlers, syncs `site/dist` to the bucket (hashed
`assets/` cached for a year, the rest revalidated) and invalidates
CloudFront.

The edge zips are reproducible (fixed mtime and mode), so a run with
unchanged handlers gets back the version already published and leaves the
distribution alone. Handler checks: `node edge/test.js`.

### GitHub configuration

| Kind | Name | Value |
| ---- | ---- | ----- |
| Repository variable | `AWS_DEPLOY_ROLE_ARN` | The `site_deploy_role_arn` output of `exiled-production` |

No secrets: the workflow authenticates through GitHub OIDC. The AWS account
ID stays out of the repository.

### First deploy

The edge functions Terraform creates hold placeholder code, so the site
only works after the workflow has run once.

1. Merge the IaC to `main`. The push-triggered `site-deploy` run on that
   merge fails (the role and the variable do not exist yet); ignore it.
2. HCP Terraform applies `exiled-production` (auto-apply).
3. Set the repository variable `AWS_DEPLOY_ROLE_ARN` to the
   `site_deploy_role_arn` output.
4. Run `site-deploy` once by hand (workflow_dispatch, from `main`).

## Updates channel

The app's Tauri updater reads
**https://exiled.denilsonlehner.com/updates/latest.json** (issue #9). It is
served by the same bucket and distribution as the site; no extra resources.

| Object | Written by | Cache-Control |
| ------ | ---------- | ------------- |
| `updates/<installer>.exe`, `updates/<installer>.exe.sig` | `release.yml`, first | long (versioned names, never overwritten) |
| `updates/latest.json` | `release.yml`, last, then invalidates `/updates/latest.json` | `no-cache` |

- [`.github/workflows/release.yml`](../.github/workflows/release.yml) runs
  on tags `v*` and assumes the same deploy role (`AWS_DEPLOY_ROLE_ARN`); the
  role trusts `refs/tags/v*` of this repository (variable
  `github_oidc_release_subject`). The job must not use a GitHub
  `environment:`, which changes the OIDC subject. Only the upload job should
  have `id-token: write`, so build-time dependencies never get the
  credentials.
- `site-deploy.yml` excludes `updates/*` from `sync --delete`, so a site
  deploy never removes a release.
- Caching: the registry module has a single default cache behaviour
  (`min_ttl` 0, `default_ttl` 1 h, `max_ttl` 24 h) and cannot add an
  ordered one for `updates/*`. With `min_ttl` 0, CloudFront honours the
  object's `Cache-Control: no-cache`, so `latest.json` is revalidated on
  every request; the invalidation also clears edge copies cached before
  the upload. An object uploaded without `Cache-Control` would be cached
  for an hour.
- Content types come from the uploader, not from CloudFront: set them
  explicitly (`application/json` for `latest.json`,
  `application/octet-stream` for the `.exe` and `.sig`) instead of relying
  on the runner's MIME guess. The updater reads the signature from
  `latest.json`; the `.sig` file is kept for manual checks.
- The edge viewer-request handler passes files through untouched (covered by
  `edge/test.js`). `edge/package.json` marks the handlers as CommonJS, since
  the repository root is an ES module package.
- The bucket is public read (as the rest of the site): installers and
  `latest.json` are public by design. Nothing secret goes under `updates/`;
  the updater private key stays in GitHub secrets.

## Checks

```sh
cd iac/production
terraform fmt -check -recursive ..
terraform init -backend=false
terraform validate
```

`init` needs an HCP Terraform token (`terraform login`) for the private
registry module. The lock file pins providers for `linux_amd64` (HCP
Terraform) and `darwin_arm64`; refresh it with
`terraform providers lock -platform=linux_amd64 -platform=darwin_arm64`.
