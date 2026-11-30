module "website" {
  source = "../../../modules/website"

  application_name   = var.application_name
  environment        = var.environment
  application_domain = var.application_domain
  hostname           = var.site_hostname
}
