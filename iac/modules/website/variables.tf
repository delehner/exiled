variable "application_name" {
  type        = string
  description = "Application's name."
}

variable "environment" {
  type        = string
  description = "Environment where the resource is running."
}

variable "application_domain" {
  type        = string
  description = "Hosted zone (and certificate domain) of the site."
}

variable "hostname" {
  type        = string
  description = "Fully qualified site hostname, one level below the zone (the wildcard certificate covers one level only)."
}

variable "edge_runtime" {
  type        = string
  default     = "nodejs22.x"
  description = "Runtime of the viewer-request and viewer-response Lambda@Edge functions."
}
