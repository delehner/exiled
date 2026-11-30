output "site_origin" {
  value = module.site.origin
}

output "site_deployment_bucket" {
  value = module.site.deployment_bucket
}

output "site_cloudfront_distribution_id" {
  value = module.site.cloudfront_distribution_id
}

output "site_deploy_role_arn" {
  value = module.site.deploy_role_arn
}
