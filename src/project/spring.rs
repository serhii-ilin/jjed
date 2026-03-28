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
