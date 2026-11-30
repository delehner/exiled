module "website" {
  source  = "app.terraform.io/denilson-lehner-portfolio/website/aws"
  version = "~> 1.0"

  application_name = var.application_name
  environment      = var.environment
  comment          = "Public site for ${var.application_name} (${var.environment})."
  domain           = var.application_domain
  dns_aliases      = [var.hostname]

  # The module default (nodejs18.x) is deprecated and AWS no longer accepts
  # new functions on it.
  application_runtime = var.edge_runtime
}
