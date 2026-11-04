//! Fresh-slot shortcuts must retain the transaction for a live target.
#[path = "support/record_probe.rs"]
mod probe;
mod support;
use std::fmt::Write;

fn generate(source: &str) -> String {
    let ast = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&ast, Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
        .c_code
}
fn native(c: &str) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::check_heap_allocations_at_exit(c);
    for opt in ["-O0", "-O2"] {
        let ws = support::Workspace::new();
        let exe =
            support::build(&cc, &c, &ws.0, &[opt, "-Werror=incompatible-pointer-types"]).unwrap();
        support::assert_lines(&support::execute(&exe, &ws.0, &[], ""), &["ok"]);
    }
}

#[test]
fn helper_scratch_does_not_scale_with_flat_record_width() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let mut measurements = Vec::new();
        for width in [8, 256] {
            let mut source = "struct Packet { Text caption\n".to_owned();
            for i in 0..width {
                writeln!(source, "Int f{i}").unwrap();
            }
            source.push_str(
                "}\nfn read_packet(view Packet packet) returns Int { return packet.f0 }\n",
            );
            let mut c = generate(&source);
            c.push_str("\n__attribute__((used)) static bool (*keep_copy)(SkUnicodeRecord_0*,const SkUnicodeRecord_0*)=sk_unicode_record_0_copy;\n__attribute__((used)) static bool (*keep_fresh)(SkUnicodeRecord_0*,const SkUnicodeRecord_0*)=sk_unicode_record_0_copy_fresh;\n__attribute__((used)) static bool (*keep_take)(SkUnicodeRecord_0*,SkUnicodeRecord_0*)=sk_unicode_record_0_take;\n__attribute__((used)) static bool (*keep_take_fresh)(SkUnicodeRecord_0*,SkUnicodeRecord_0*)=sk_unicode_record_0_take_fresh;\n__attribute__((used)) static void (*keep_reset)(SkUnicodeRecord_0*,SkMemoryRegion*)=sk_unicode_record_0_reset;\n");
            let ws = support::Workspace::new();
            support::build(&cc, &c, &ws.0, &[opt, "-fstack-usage", "-fno-inline"]).unwrap();
            let mut frames = std::collections::BTreeMap::new();
            for file in std::fs::read_dir(&ws.0).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_some_and(|e| e == "su") {
                    for line in std::fs::read_to_string(path).unwrap().lines() {
                        let p: Vec<_> = line.split('\t').collect();
                        if p.len() == 3 {
                            frames.insert(
                                p[0].rsplit(':').next().unwrap().to_owned(),
                                p[1].parse::<u64>().unwrap(),
                            );
                        }
                    }
                }
            }
            for name in [
                "reset",
                "copy_fields",
                "copy_fresh",
                "take_fresh",
                "take",
                "copy",
            ] {
                assert!(
                    frames.contains_key(&format!("sk_unicode_record_0_{name}")),
                    "missing stack evidence: {frames:?}"
                );
            }
            measurements.push(frames);
        }
        for name in ["reset", "copy_fields", "copy_fresh", "take_fresh", "take"] {
            let name = format!("sk_unicode_record_0_{name}");
            assert!(
                measurements[1][&name] <= measurements[0][&name] + 128,
                "record-sized scratch returned in {name}: {measurements:?}"
            );
        }
        let name = "sk_unicode_record_0_copy";
        assert!(
            measurements[1][name] >= measurements[0][name] + 512,
            "live-target copy retains its separate transaction"
        );
    }
}

#[test]
fn fresh_failures_restore_empty_slots_and_live_copy_handles_owned_source_alias() {
    let c = probe::instrument(&generate(
        "struct Row { Text first Int marker Int a Int b Int c Int List values Text last }\nstruct Node { Text name Int a Int b Int c Int d Node List children }\nfn count(view Row item) returns Int { return item.marker }",
    ));
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let body = r#"
#define CHECK(x) do { if(!(x)) { fprintf(stderr,"failed: %s at %d\n",#x,__LINE__); return 1; } } while(0)
static bool row_empty(SkUnicodeRecord_0 *r,SkMemoryRegion *region) {
    return !r->first.value.block && !r->last.value.block && !r->values.data && !r->values.length && !r->values.capacity && !r->marker && !r->a && !r->b && !r->c && r->__sku_region==region && r->first.region==region && r->last.region==region && r->values.region==region;
}
int main(void) {
    SkUnicodeRecord_0 source; sk_unicode_record_0_reset(&source,NULL);
    CHECK(sk_unicode_binding_assign_utf8(&source.first,(const unsigned char*)"first",5,SIZE_MAX,NULL));
    CHECK(sk_unicode_binding_assign_utf8(&source.last,(const unsigned char*)"last",4,SIZE_MAX,NULL));
    SkInt number=7; CHECK(sk_unicode_pod_list_int_push(&source.values,&number,NULL)); source.marker=42; source.a=1; source.b=2; source.c=3;
    SkMemoryRegion region; CHECK(sk_mem_region_init(&region,64,true));
    SkUnicodeRecord_0 regional; sk_unicode_record_0_reset(&regional,&region);
    CHECK(sk_unicode_record_0_copy_fresh(&regional,&source));
    const SkUnicodeTextBlock *foreign=regional.first.value.block;
    SkUnicodeRecord_0 target; sk_unicode_record_0_reset(&target,NULL);
    size_t live=sk_test_allocations;
    for(int moving=0;moving<2;++moving) {
        for(size_t budget=0;budget<3;++budget) {
            rp_budget=budget;
            CHECK(!(moving ? sk_unicode_record_0_take_fresh(&target,&regional) : sk_unicode_record_0_copy_fresh(&target,&source)));
            CHECK(rp_budget==SIZE_MAX && sk_test_allocations==live && row_empty(&target,NULL));
            CHECK(source.marker==42 && source.a==1 && source.b==2 && source.c==3 && source.values.data[0]==7);
            CHECK(regional.marker==42 && regional.first.value.block==foreign && regional.values.data[0]==7);
        }
    }
    CHECK(sk_unicode_record_0_take_fresh(&target,&regional));
    CHECK(row_empty(&regional,&region) && target.marker==42 && target.a==1 && target.b==2 && target.c==3 && target.first.value.block!=source.first.value.block);
    sk_mem_region_clear(&region); sk_mem_region_destroy(&region);
    sk_unicode_record_0_drop(&regional);
    target.values.data[0]=99;
    CHECK(source.values.data[0]==7 && target.values.data[0]==99);
    SkMemoryRegion tiny; CHECK(sk_mem_region_init(&tiny,1,false));
    SkUnicodeRecord_0 limited; sk_unicode_record_0_reset(&limited,&tiny);
    CHECK(!sk_unicode_record_0_copy_fresh(&limited,&source) && tiny.failed);
    CHECK(row_empty(&limited,&tiny));
    CHECK(!sk_unicode_record_0_take_fresh(&limited,&source));
    CHECK(source.marker==42 && source.values.data[0]==7 && row_empty(&limited,&tiny));
    CHECK(!sk_unicode_record_0_copy_fresh(&limited,&limited));
    sk_unicode_record_0_drop(&limited); sk_mem_region_destroy(&tiny);
    CHECK(sk_unicode_record_0_copy(&source,&source) && sk_unicode_record_0_take(&source,&source));
    sk_unicode_record_0_drop(&target); sk_unicode_record_0_reset(&target,NULL);
    CHECK(sk_unicode_record_0_take_fresh(&target,&source)); CHECK(row_empty(&source,NULL));
    sk_unicode_record_0_drop(&target); sk_unicode_record_0_drop(&source);
    SkUnicodeRecord_1 leaf; sk_unicode_record_1_reset(&leaf,NULL);
    SkUnicodeRecord_1 tree; sk_unicode_record_1_reset(&tree,NULL);
    CHECK(sk_unicode_binding_assign_utf8(&leaf.name,(const unsigned char*)"leaf",4,SIZE_MAX,NULL));
    leaf.a=1; leaf.b=2; leaf.c=3; leaf.d=4;
    CHECK(sk_unicode_binding_assign_utf8(&tree.name,(const unsigned char*)"tree",4,SIZE_MAX,NULL));
    CHECK(sk_unicode_aggregate_list_0_push(&tree.children,&leaf,NULL));
    /* The live target owns its source: only the public transaction is valid. */
    CHECK(sk_unicode_record_1_copy(&tree,&tree.children.data[0]));
    CHECK(sk_unicode_text_view(tree.name.value).info.scalars==4 && !tree.children.length && tree.a==1 && tree.b==2 && tree.c==3 && tree.d==4);
    sk_unicode_record_1_drop(&tree); sk_unicode_record_1_drop(&leaf);
    CHECK(sk_test_allocations==0); puts("ok"); return 0;
}
"#;
    native(&format!("{prefix}\n{body}"));
}

#[test]
fn reset_preserves_typed_zero_and_nested_allocator_identity() {
    let c = generate(
        r#"
external struct Foreign { i32 number Bool valid }
struct Child { Text name }
label State { Ready=1 Busy=2 }
struct Mixed {
    Child child Text name Path path Int List values Text List words State List states
    Foreign native Vec2 position Vec3 direction Vec4 vector Color tint Rect area
    Angle angle Duration delay ByteSize size Bool enabled Char byte Symbol symbol
}
new Vec4 force_vector={x=1.0,y=2.0,z=3.0,w=4.0}
Canvas force_canvas=canvas(1,1)
"#,
    );
    let prefix = &c[..c.find("int main(void)").unwrap()];
    let body = r#"
int main(void) {
    SkMemoryRegion region;
    if(!sk_mem_region_init(&region,256,false)) return 1;
    SkUnicodeRecord_2 value;
    memset(&value,0xa5,sizeof(value));
    sk_unicode_record_2_reset(&value,&region);
    if(value.__sku_region!=&region || value.child.__sku_region!=&region || value.child.name.value.block || value.child.name.region!=&region) return 1;
    if(value.name.value.block || value.name.borrowed || value.path.data || value.path.bytes || value.path.borrowed) return 1;
    if(value.name.region!=&region || value.path.region!=&region || value.values.region!=&region || value.words.region!=&region || value.states.region!=&region) return 1;
    if(value.values.data || value.values.length || value.values.capacity || value.words.data || value.words.length || value.words.capacity || value.states.data || value.states.length || value.states.capacity) return 1;
    if(value.native.number || value.native.valid || value.position.x || value.position.y || value.direction.x || value.direction.y || value.direction.z) return 1;
    if(value.vector.x || value.vector.y || value.vector.z || value.vector.w || value.tint.r || value.tint.g || value.tint.b || value.tint.a) return 1;
    if(value.area.x || value.area.y || value.area.width || value.area.height || value.angle || value.delay || value.size || value.enabled || value.byte || value.symbol) return 1;
    value.native.number=13; value.native.valid=true;
    value.position.x=1; value.position.y=2; value.direction.x=3; value.direction.z=4;
    value.vector.w=5; value.tint.a=6; value.area.width=7; value.angle=0.5f;
    value.delay=99; value.size=88; value.enabled=true; value.byte=255; value.symbol=0x1f642;
    SkUnicodeRecord_2 copied; sk_unicode_record_2_reset(&copied,NULL);
    if(!sk_unicode_record_2_copy_fresh(&copied,&value)) return 1;
    if(copied.__sku_region || copied.child.__sku_region || copied.native.number!=13 || !copied.native.valid) return 1;
    if(copied.position.x!=1 || copied.position.y!=2 || copied.direction.x!=3 || copied.direction.z!=4 || copied.vector.w!=5) return 1;
    if(copied.tint.a!=6 || copied.area.width!=7 || copied.angle!=0.5f || copied.delay!=99 || copied.size!=88 || !copied.enabled || copied.byte!=255 || copied.symbol!=0x1f642) return 1;
    sk_unicode_record_2_drop(&copied);
    sk_unicode_record_2_drop(&value); sk_mem_region_destroy(&region);
    puts("ok"); return 0;
}
"#;
    native(&format!("{prefix}\n{body}"));
}
