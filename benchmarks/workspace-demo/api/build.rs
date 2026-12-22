fn main() {
    tonic_prost_build::compile_protos("../contracts/proto/users/v1/users.proto").unwrap();
}
