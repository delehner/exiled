output "origin" {
  value = module.website.origin
}

output "deployment_bucket" {
  value = module.website.deployment_bucket
}

output "cloudfront_distribution_id" {
  value = module.website.cloudfront_distribution_id
}

output "deploy_role_arn" {
  value = aws_iam_role.deploy.arn
}
