output "cloudfront_distribution_id" {
  description = "CloudFront distribution ID (cache invalidation on deploy)."
  value       = module.website.cloudfront.id
}

output "cloudfront_domain_name" {
  description = "CloudFront domain name."
  value       = module.website.cloudfront.domain_name
}

output "deployment_bucket" {
  description = "S3 bucket that receives the built site."
  value       = element(split(":::", module.website.artifacts_bucket.arn), 1)
}

output "origin" {
  description = "Public origin of the site."
  value       = "https://${var.hostname}"
}

output "cloudfront_distribution_arn" {
  description = "CloudFront distribution ARN (deploy role policy)."
  value       = module.website.cloudfront.arn
}

output "deployment_bucket_arn" {
  description = "ARN of the deployment bucket (deploy role policy)."
  value       = module.website.artifacts_bucket.arn
}

output "edge_function_names" {
  description = "Lambda@Edge functions created by the registry module, by event (`request`, `response`)."
  value = {
    request  = "${var.application_name}-edge-request-${var.environment}"
    response = "${var.application_name}-edge-response-${var.environment}"
  }
}
