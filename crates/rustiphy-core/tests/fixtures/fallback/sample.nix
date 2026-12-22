{ pkgs ? import <nixpkgs> { } }:

let
  # A comment: hidden = 1;
  version = "1.0";
  greet = name: "hello ${name}";
  helpers = import ./lib/helpers.nix;
in
{
  shell = pkgs.mkShell {
    buildInputs = [ pkgs.hello ];
  };
}
