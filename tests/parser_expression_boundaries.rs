use v01::ast_nodes::{Expression, Statement};
fn parse(source: &str) -> Result<v01::ast_nodes::Program, String> {
    v01::parser::parse_program(&v01::lexer::lex(source).unwrap())
}
#[test]
fn assignments_keep_struct_and_nested_call_braces_without_consuming_enclosing_block() {
    let program = parse("new Vec3 point = {x = 1, y = 2, z = 3}\nif true { point = {x = 4, y = 5, z = 6} }\noutput(point.x)").unwrap();
    let Statement::IfStatement { then_block, .. } = &program.statements[1] else {
        panic!()
    };
    assert!(
        matches!(&then_block.statements[0],Statement::Assignment { value,.. } if matches!(value.as_ref(),Expression::StructConstruction {fields} if fields.len()==3))
    );
    assert_eq!(program.statements.len(), 3);
}
#[test]
fn capability_declarations_keep_inline_struct_arguments() {
    let program = parse("fn echo(Vec3 value) returns Vec3 { return value }\nTask(Vec3) work = run echo({x = 1, y = 2, z = 3})\nnew Vec3 value = wait work").unwrap();
    assert_eq!(program.statements.len(), 3);
    assert!(
        matches!(&program.statements[1],Statement::VarDecl { value,.. } if matches!(value.as_ref(),Expression::RunTask {args,..} if matches!(&args[0],Expression::StructConstruction {fields} if fields.len()==3)))
    );
}
#[test]
fn malformed_assignment_struct_still_has_coded_parse_error() {
    let error = parse("new Vec3 value = {x = 1, y = 2, z = 3}\nvalue = {x = 1, y = 2").unwrap_err();
    assert!(
        error.contains("Parse error") && error.contains("SC-PARSE-211"),
        "{error}"
    );
}
