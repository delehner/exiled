variable "environment" {
  type        = string
  description = "The environment for this resource."
  default     = "production"
}

variable "application_name" {
  type        = string
  description = "The application name for this resource."
  default     = "exiled"
}

variable "application_domain" {
  type        = string
  description = "Root domain for this application (hosted zone, from core-infra-aws)."
  default     = "denilsonlehner.com"
}

variable "site_hostname" {
  type        = string
  description = "Hostname of the public site, one level below the zone (the wildcard certificate covers one level only). Also the contact URL in the app's User-Agent."
  default     = "exiled.denilsonlehner.com"
}

variable "github_oidc_subject" {
  type        = string
  description = "Exact GitHub OIDC `sub` claim allowed to assume the site deploy role: the default branch of this repository, in GitHub's immutable subject format (repo:<owner>@<owner_id>/<repo>@<repo_id>:ref:...), which this repository uses."
  default     = "repo:delehner@39555258/exiled@1477145544:ref:refs/heads/main"
}

variable "github_oidc_release_subject" {
  type        = string
  description = "GitHub OIDC `sub` pattern (StringLike) also allowed to assume the site deploy role: release tags `v*` of this repository, in the same immutable subject format. Used by release.yml to publish the updater channel under `updates/`."
  default     = "repo:delehner@39555258/exiled@1477145544:ref:refs/tags/v*"
}
