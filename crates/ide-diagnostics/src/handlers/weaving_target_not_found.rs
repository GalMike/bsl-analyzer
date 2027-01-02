use crate::define_metadata;
use crate::metadata::*;
use crate::{Diagnostic, DiagnosticCode, DiagnosticsContext};
use hir::platform_facts::{
    is_managed_form_event_handler, is_module_event_handler, EventModuleOwner,
};
use hir::SymbolTree;
use stdx::case::eq_ignore_case;
use syntax::{ast, ast::AstNode, SyntaxKind, SyntaxNode, TextRange};

pub const METADATA: DiagnosticMetadata = define_metadata! {
    diagnostic_type: DiagnosticType::Error,
    severity: DiagnosticSeverityLevel::Major,
    scope: DiagnosticScope::Bsl,
    modules: &[],
    minutes_to_fix: 5,
    activated_by_default: true,
    compatibility_mode: DiagnosticCompatibilityMode::Undefined,
    tags: &[MetadataTag::Standard, MetadataTag::Suspicious],
    can_locate_on_project: false,
    extra_min_for_complexity: 0.0,
    lsp_severity_override: "",
};

/// Report extension annotations that name a method the paired base module does not declare.
///
/// The platform matches the name in the annotation exactly, letter case included. An event
/// of the module is the exception: it may be intercepted in any letter case and without a
/// handler in the base module, so event names are left alone.
pub fn check(ctx: &DiagnosticsContext, base_symbols: &SymbolTree) -> Vec<Diagnostic> {
    let code = DiagnosticCode::WeavingTargetNotFound;
    if ctx.is_disabled_with_metadata(code) {
        return Vec::new();
    }

    let parse = ctx.parse();
    let ext_symbols = ctx.symbol_tree();
    let metadata = ctx.module_metadata();
    let owner = EventModuleOwner::from_metadata(&metadata, || ctx.file_path());
    let mut diagnostics = Vec::new();

    for method in ext_symbols.methods() {
        let Some(node) = method.syntax_node(&parse) else {
            continue;
        };
        let Some(target) = hir::interceptor_target(&node)
            .map(|interception| interception.target)
            .or_else(|| hir::extract_change_and_validate(&node).map(|control| control.target))
        else {
            continue;
        };
        if is_event_name(&target, owner) {
            continue;
        }
        let declared: Vec<&str> = base_symbols
            .methods()
            .map(|base| base.decl.name.as_str())
            .filter(|name| eq_ignore_case(name, &target))
            .collect();
        if declared.contains(&target.as_str()) {
            continue;
        }

        let message = match declared.first() {
            Some(name) => format!(
                "В расширяемом модуле нет метода «{target}»: платформа различает регистр \
                 в аннотации, метод объявлен как «{name}»"
            ),
            None => format!("В расширяемом модуле нет метода «{target}»"),
        };
        diagnostics.push(Diagnostic {
            code,
            message,
            severity: ctx.severity(code),
            range: target_range(&node).unwrap_or(method.source_range),
            tags: ctx.tags(code),
            fixes: vec![],
        });
    }

    diagnostics
}

fn is_event_name(name: &str, owner: EventModuleOwner) -> bool {
    is_module_event_handler(name, owner)
        || (owner.module_type == bsl_metadata::ModuleType::FormModule
            && is_managed_form_event_handler(name))
}

/// The string literal of the annotation that names the target.
fn target_range(method: &SyntaxNode) -> Option<TextRange> {
    method
        .children()
        .filter_map(ast::Annotation::cast)
        .filter(|annotation| {
            matches!(
                annotation.kind_token().map(|token| token.kind()),
                Some(
                    SyntaxKind::ANN_AROUND
                        | SyntaxKind::ANN_BEFORE
                        | SyntaxKind::ANN_AFTER
                        | SyntaxKind::ANN_CHANGE_AND_VALIDATE
                )
            )
        })
        .find_map(|annotation| {
            annotation
                .syntax()
                .descendants_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.kind() == SyntaxKind::STRING)
                .map(|token| token.text_range())
        })
}
