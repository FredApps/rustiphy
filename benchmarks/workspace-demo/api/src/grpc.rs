pub mod pb {
    tonic::include_proto!("users.v1");
}

use pb::user_service_server::UserService;
use pb::{GetUserRequest, UserReply};
use tonic::{Request, Response, Status};

pub struct Users;

#[tonic::async_trait]
impl UserService for Users {
    async fn get_user(&self, r: Request<GetUserRequest>) -> Result<Response<UserReply>, Status> {
        let id = r.into_inner().id;
        Ok(Response::new(UserReply { email: format!("{id}@demo.test"), id }))
    }
}
