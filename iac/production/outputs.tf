output "site_origin" {
  description = "Public origin of the site."
  value       = module.us-east-1.site_origin
}

output "site_deployment_bucket" {
  description = "S3 bucket that receives the built site."
  value       = module.us-east-1.site_deployment_bucket
}

output "site_cloudfront_distribution_id" {
  description = "CloudFront distribution ID of the site."
  value       = module.us-east-1.site_cloudfront_distribution_id
}

output "site_deploy_role_arn" {
  description = "IAM role assumed by site-deploy.yml through GitHub OIDC."
  value       = module.us-east-1.site_deploy_role_arn
}
