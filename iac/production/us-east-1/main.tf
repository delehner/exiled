module "site" {
  source = "./site"

  application_name    = var.application_name
  environment         = var.environment
  application_domain  = var.application_domain
  site_hostname       = var.site_hostname
  github_oidc_subject = var.github_oidc_subject

  github_oidc_release_subject = var.github_oidc_release_subject
}
