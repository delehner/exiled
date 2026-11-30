provider "aws" {
  region = "us-east-1"

  default_tags {
    tags = {
      Provider    = "Terraform"
      Project     = "exiled"
      Environment = "Production"
    }
  }
}
