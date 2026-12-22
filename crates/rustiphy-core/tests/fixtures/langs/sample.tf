terraform {
  required_version = ">= 1.0"
}

variable "region" {
  type    = string
  default = "eu"
}

# Doc.
# More.
resource "aws_instance" "web" {
  ami   = data.aws_ami.base.id
  count = length(var.region)
}

data "aws_ami" "base" {
  owners = ["self"]
}

module "network" {
  source = "./modules/network"
}

output "ip" {
  value = aws_instance.web.public_ip
}

locals {
  name = "x"
}
