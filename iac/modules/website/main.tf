module "website" {
  source  = "app.terraform.io/denilson-lehner-portfolio/website/aws"
  version = "~> 1.0"

  application_name = var.application_name
  environment      = var.environment
  comment          = "Public site for ${var.application_name} (${var.environment})."
  domain           = var.application_domain
  dns_aliases      = [var.hostname]

  # Pinned here (same as the registry module's v1 default) so a module
  # upgrade never moves the edge runtime without a change in this repository.
  application_runtime = var.edge_runtime
}
