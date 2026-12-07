use bollard::{Docker, plugin::ContainerSummary, query_parameters::ListContainersOptions};
use std::{collections::HashMap};


pub struct ImageViewerService {
    docker : Docker
}

impl ImageViewerService {

    pub fn new(docker : Docker) -> Self {
        Self { docker }
    } 
}