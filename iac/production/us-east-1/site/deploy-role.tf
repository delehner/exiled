# Role assumed through GitHub OIDC by .github/workflows/site-deploy.yml
# (main) and .github/workflows/release.yml (tags v*, uploads the updater
# channel under updates/). Dedicated to this site instead of the
# account-wide `github-oidc` role (core-infra-aws), which still has
# AdministratorAccess: this one can only sync the deployment bucket,
# invalidate and update this distribution, and publish the two Lambda@Edge
# functions. The OIDC provider itself is shared and managed by
# core-infra-aws.
#
# One role for both workflows (decided in issue #9) rather than a separate
# release role: pushing a v* tag needs the same repository write access as
# pushing to main (unprotected on GitHub Free), so a second role would not
# add a trust boundary, only a second ARN and repository variable. To keep
# third-party build code (crate build scripts, npm hooks) away from these
# credentials, release.yml should grant `id-token: write` only to the job
# that uploads, not to the job that builds.

data "aws_caller_identity" "current" {}

data "aws_region" "current" {}

# Same lookup as the registry website module (its viewer certificate).
data "aws_acm_certificate" "site" {
  domain   = var.application_domain
  statuses = ["ISSUED"]
}

data "aws_iam_openid_connect_provider" "github" {
  url = "https://token.actions.githubusercontent.com"
}

locals {
  edge_function_arns = [
    for name in values(module.website.edge_function_names) :
    "arn:aws:lambda:${data.aws_region.current.region}:${data.aws_caller_identity.current.account_id}:function:${name}"
  ]
}

data "aws_iam_policy_document" "deploy_assume_role" {
  statement {
    sid     = "GitHubActionsMainAndReleaseTags"
    effect  = "Allow"
    actions = ["sts:AssumeRoleWithWebIdentity"]

    principals {
      type        = "Federated"
      identifiers = [data.aws_iam_openid_connect_provider.github.arn]
    }

    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:aud"
      values   = ["sts.amazonaws.com"]
    }

    # Both values are in the immutable subject format (owner and repository
    # IDs), so a renamed or recreated repository cannot match. The main
    # subject has no wildcard, so StringLike matches it exactly.
    condition {
      test     = "StringLike"
      variable = "token.actions.githubusercontent.com:sub"
      values = [
        var.github_oidc_subject,
        var.github_oidc_release_subject,
      ]
    }
  }
}

resource "aws_iam_role" "deploy" {
  name                 = "${data.aws_region.current.region}-${var.application_name}-site-deploy-${var.environment}"
  description          = "Deploys the ${var.site_hostname} site from GitHub Actions (main and v* release tags)."
  assume_role_policy   = data.aws_iam_policy_document.deploy_assume_role.json
  max_session_duration = 3600

  lifecycle {
    ignore_changes = [tags]
  }
}

data "aws_iam_policy_document" "deploy" {
  statement {
    sid       = "ListDeploymentBucket"
    actions   = ["s3:ListBucket"]
    resources = [module.website.deployment_bucket_arn]
  }

  # Also covers release.yml writing updates/ (installer, .sig, latest.json).
  statement {
    sid = "WriteDeploymentBucket"
    actions = [
      "s3:PutObject",
      "s3:DeleteObject",
    ]
    resources = ["${module.website.deployment_bucket_arn}/*"]
  }

  statement {
    sid = "Distribution"
    actions = [
      "cloudfront:CreateInvalidation",
      "cloudfront:GetInvalidation",
      "cloudfront:GetDistributionConfig",
      "cloudfront:UpdateDistribution",
    ]
    resources = [module.website.cloudfront_distribution_arn]
  }

  # UpdateDistribution resends the viewer certificate. The Service
  # Authorization Reference lists no ACM dependency for it, but the
  # CloudFront guide says the caller must be allowed to use the certificate:
  # read-only, on this certificate only.
  statement {
    sid       = "DistributionCertificate"
    actions   = ["acm:DescribeCertificate"]
    resources = [data.aws_acm_certificate.site.arn]
  }

  # ListDistributions has no resource-level permissions (it only accepts "*"):
  # the workflow uses it, read-only, to find the distribution by its alias.
  statement {
    sid       = "FindDistribution"
    actions   = ["cloudfront:ListDistributions"]
    resources = ["*"]
  }

  # Publishing the edge handlers and associating the new versions with the
  # distribution (CloudFront checks GetFunction and EnableReplication* on the
  # version being associated).
  statement {
    sid = "EdgeFunctions"
    actions = [
      "lambda:GetFunction",
      "lambda:GetFunctionConfiguration",
      "lambda:UpdateFunctionCode",
      "lambda:PublishVersion",
      "lambda:EnableReplication*",
    ]
    resources = concat(
      local.edge_function_arns,
      [for arn in local.edge_function_arns : "${arn}:*"],
    )
  }

  # The Lambda@Edge replicator service-linked role normally exists already
  # (household created it); allowed only for that service in case it does not.
  statement {
    sid       = "EdgeReplicatorRole"
    actions   = ["iam:CreateServiceLinkedRole"]
    resources = ["arn:aws:iam::${data.aws_caller_identity.current.account_id}:role/aws-service-role/replicator.lambda.amazonaws.com/*"]

    condition {
      test     = "StringEquals"
      variable = "iam:AWSServiceName"
      values   = ["replicator.lambda.amazonaws.com"]
    }
  }
}

resource "aws_iam_role_policy" "deploy" {
  name   = "${var.application_name}-site-deploy-${var.environment}"
  role   = aws_iam_role.deploy.id
  policy = data.aws_iam_policy_document.deploy.json
}
