variable "environment" {
  type        = string
  description = "The environment for this resource."
}

variable "application_name" {
  type        = string
  description = "The application name for this resource."
}

variable "application_domain" {
  type        = string
  description = "Root domain for this application (hosted zone)."
}

variable "site_hostname" {
  type        = string
  description = "Hostname of the public site."
}

variable "github_oidc_subject" {
  type        = string
  description = "GitHub OIDC `sub` claim allowed to assume the site deploy role."
}

variable "github_oidc_release_subject" {
  type        = string
  description = "GitHub OIDC `sub` pattern (release tags) also allowed to assume the site deploy role."
}
