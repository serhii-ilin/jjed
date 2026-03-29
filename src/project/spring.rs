/// Spring Boot awareness utilities
/// Detects common Spring annotations and configuration patterns
#[allow(dead_code)]
pub const SPRING_ANNOTATIONS: &[&str] = &[
    "@SpringBootApplication",
    "@RestController",
    "@Controller",
    "@Service",
    "@Repository",
    "@Component",
    "@Configuration",
    "@Bean",
    "@Autowired",
    "@Inject",
    "@Value",
    "@RequestMapping",
    "@GetMapping",
    "@PostMapping",
    "@PutMapping",
    "@DeleteMapping",
    "@PatchMapping",
    "@PathVariable",
    "@RequestParam",
    "@RequestBody",
    "@ResponseBody",
    "@ResponseStatus",
    "@ExceptionHandler",
    "@ControllerAdvice",
    "@Entity",
    "@Table",
    "@Id",
    "@GeneratedValue",
    "@Column",
    "@Transactional",
    "@EnableAutoConfiguration",
    "@ComponentScan",
];

#[allow(dead_code)]
pub const SPRING_CONFIG_FILES: &[&str] = &[
    "application.properties",
    "application.yml",
    "application.yaml",
];

#[allow(dead_code)]
pub fn is_spring_annotation(word: &str) -> bool {
    SPRING_ANNOTATIONS.contains(&word)
}

#[allow(dead_code)]
pub fn is_spring_config_file(name: &str) -> bool {
    SPRING_CONFIG_FILES.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spring_annotations() {
        assert!(is_spring_annotation("@SpringBootApplication"));
        assert!(is_spring_annotation("@RestController"));
        assert!(is_spring_annotation("@Autowired"));
        assert!(!is_spring_annotation("@Unknown"));
        assert!(!is_spring_annotation("SpringBootApplication"));
    }

    #[test]
    fn test_spring_config_files() {
        assert!(is_spring_config_file("application.properties"));
        assert!(is_spring_config_file("application.yml"));
        assert!(is_spring_config_file("application.yaml"));
        assert!(!is_spring_config_file("config.xml"));
        assert!(!is_spring_config_file(""));
    }

    #[test]
    fn test_annotations_not_empty() {
        assert!(!SPRING_ANNOTATIONS.is_empty());
    }

    #[test]
    fn test_config_files_not_empty() {
        assert!(!SPRING_CONFIG_FILES.is_empty());
    }
}
