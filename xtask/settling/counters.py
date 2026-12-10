import sys, re
path, pyexpr = sys.argv[1], sys.argv[2]   # pyexpr: 'host.python.contains_key(&(sheet, *o))' or 'host.is_python(&(sheet, *o))'
src = open(path).read()
old = """                *o != anchor
                    && r.contains(c)
                    && !(host.first_round && (host.exprs.contains_key(&(sheet, *o)) || %s))
                    && standing.outranks_at(((sheet, *o), Some(*r)), ((sheet, anchor), own.copied()), c)
            })""" % pyexpr
assert src.count(old) == 1, "closure text not found once"
new = """                let recalculated = host.exprs.contains_key(&(sheet, *o)) || %s;
                let held = *o != anchor && r.contains(c) && standing.outranks_at(((sheet, *o), Some(*r)), ((sheet, anchor), own.copied()), c);
                #[cfg(test)]
                if held && recalculated {
                    if host.first_round {
                        ENUM_EXEMPT_FIRED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    } else {
                        ENUM_LATER_BLOCKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                held && !(host.first_round && recalculated)
            })""" % pyexpr
src = src.replace(old, new)
anchor_txt = "#[cfg(test)]\nthread_local! {"
assert anchor_txt in src
src = src.replace(anchor_txt, """/// Enumeration counters (scratch, not for commit): the first-round exemption deciding a cell, and
/// a recalculated owner's stored spill blocking an anchor from round two on.
#[cfg(test)]
pub(crate) static ENUM_EXEMPT_FIRED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
pub(crate) static ENUM_LATER_BLOCKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

""" + anchor_txt, 1)
open(path, "w").write(src)
print("patched", path)
