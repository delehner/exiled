module "us-east-1" {
  source = "./us-east-1"

  environment         = var.environment
  application_name    = var.application_name
  application_domain  = var.application_domain
  site_hostname       = var.site_hostname
  github_oidc_subject = var.github_oidc_subject

  github_oidc_release_subject = var.github_oidc_release_subject
}
