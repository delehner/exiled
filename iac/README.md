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
            └── deploy-role.tf # GitHub OIDC role for site-deploy.yml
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
| Deploy role | `us-east-1-exiled-site-deploy-production`: trusts only `main` of this repository; S3 list/put/delete on the deployment bucket, invalidate/update this distribution, publish the two edge functions |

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
