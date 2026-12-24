//! All-in-one entry point for the Arrowhead framework.

pub use arrowhead_message as message;
pub use arrowhead_node as node;

/// Run the greeting from the original Arrowhead repository starter.
pub fn test_template_function() {
    println!("Hello from victory-template!");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_test_template_function() {
        test_template_function();
    }
}
