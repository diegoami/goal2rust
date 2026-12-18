//! T41, the long-routine pilot: `rare.listing_0791_7B77` (`retf 4`, 424 Python lines, 14 guest-call sites). Like `pilot_quick`, a
//! listing-faithful port: a `pc` loop over the basic blocks, each Rust statement following the Python statement (`# 7B77 push bp`...) it
//! translates, with the registers read in the order the Python expression reads them. The idioms are `listing.rs`.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::listing::*;
use crate::mem::M16;
use crate::regs::Regs;

pub const LISTING_7B77: &str = "0791:7B77";

/// `mov ax, 0x..; push ax` style: `r.ax=N`, then `r.push(r.ax)` (the whole of AX).
fn set_push_ax<H: crate::host::Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    r.set(Reg::Ax, n);
    let ax = get(h, r, Reg::Ax)?;
    r.push(h, ax)
}

/// `mov al, N; push ax`: AL replaced (AX read first), then `r.push(r.ax)`.
fn al_push_ax<H: crate::host::Host>(h: &mut H, r: &mut Regs, n: u32) -> Res<(), H> {
    put_al(h, r, n)?;
    let ax = get(h, r, Reg::Ax)?;
    r.push(h, ax)
}

/// `mov dx, k; mul dx`: `r.dx=k`, then `_v=r.ax*r.dx; r.ax=_v; r.dx=_v >> 16`.
fn mul_by<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: u32) -> Res<(), H> {
    r.set(Reg::Dx, k);
    mul_dx(h, r)
}

/// `mov word ptr [bp + k], reg`.
fn mov_local_reg<H: crate::host::Host>(h: &mut H, r: &mut Regs, k: i64, reg: Reg, at: &str) -> Res<(), H> {
    store_local16_reg(h, r, k, reg, at)
}

/// `les di, ptr [bp + 6]; push es; push di`: the far pointer argument pushed again.
fn push_arg<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<(), H> {
    les_bp(h, r, 6)?;
    push_es_di(h, r)
}

/// `les di, ptr [bp - 0xa]; mov al, byte ptr es:[di]; xor ah, ah`: the byte of the record the local far pointer names, in AX.
fn record_byte<H: crate::host::Host>(h: &mut H, r: &mut Regs) -> Res<bool, H> {
    les_bp(h, r, -10)?;
    mov_al_es_di(h, r, 0)?;
    xor_ah_ah(h, r)
}

/// `inc word ptr [seg:off]`: `_v=(_read(...) + 1) & 65535; _write(...); z=_v==0`.
fn inc_word<H: crate::host::Host>(h: &mut H, r: &mut Regs, seg: u32, off: i64, at: &str) -> Res<bool, H> {
    let v = (rd(h, r, seg, off, 16)? + 1) & M16;
    wr(h, r, seg, off, 16, v, at)?;
    Ok(v == 0)
}

pub async fn listing_7b77<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut pc: u32 = 0x7B77;
    let (mut z, mut unsigned) = (false, 0i64);
    loop {
        match pc {
            0x7B77 => {
                cx.with(|h| -> Res<(), H> {
                    let bp = get(h, &mut r, Reg::Bp)?;                                  // 7B77 push bp
                    r.push(h, bp)?;
                    let sp = get(h, &mut r, Reg::Sp)?;                                  // 7B78 mov bp, sp
                    r.set(Reg::Bp, sp);
                    let sp = get(h, &mut r, Reg::Sp)?;                                  // 7B7A sub sp, 0xa
                    let v = sp.wrapping_sub(10) & M16;
                    r.set(Reg::Sp, v);
                    les_bp(h, &mut r, 6)?;                                              // 7B7D les di, ptr [bp + 6]
                    mov_ax_es_di(h, &mut r, 0xd)?;                                      // 7B80 mov ax, word ptr es:[di + 0xd]
                    mul_by(h, &mut r, 20)?;                                             // 7B84 mov dx, 0x14; 7B87 mul dx
                    les_ds(h, &mut r, 0xa91b)?;                                         // 7B89 les di, ptr [0xa91b]
                    z = add_di_ax(h, &mut r)?;                                          // 7B8D add di, ax
                    mov_local_reg(h, &mut r, -6, Reg::Di, "0791:7B8F")?;                // 7B8F mov word ptr [bp - 6], di
                    mov_local_reg(h, &mut r, -4, Reg::Es, "0791:7B92")?;                // 7B92 mov word ptr [bp - 4], es
                    push_arg(h, &mut r)                                                 // 7B95 les di, ptr [bp + 6]; 7B98 push es; 7B99 push di
                })?;
                (r, _) = lcall(cx, r, "0791:2974", 2, "0791:7B9E", true).await?;          // 7B9B call 0x2974
                cx.with(|h| -> Res<(), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7B9E push ax
                    r.push(h, ax)
                })?;
                (r, _) = lcall(cx, r, "0791:7A43", 1, "0791:7BA2", false).await?;         // 7B9F call 0x7a43
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // 7BA2 or al, al
                pc = if !z { 0x7BA9 } else { 0x7BA6 };                                  // 7BA4 jne 0x7ba9
            }
            0x7BA6 => pc = 0x7CBF,                                                      // 7BA6 jmp 0x7cbf
            0x7BA9 => {
                cx.with(|h| al_push_ax(h, &mut r, 0x33))?;                              // 7BA9 mov al, 0x33; 7BAB push ax
                (r, _) = lcall(cx, r, "0791:2AD4", 1, "0791:7BAF", false).await?;         // 7BAC call 0x2ad4
                cx.with(|h| -> Res<(), H> {
                    set_push_ax(h, &mut r, 0xcfe)?;                                     // 7BAF mov ax, 0xcfe; 7BB2 push ax
                    push_ds_word(h, &mut r, 0x82ee)?;                                   // 7BB3 push word ptr [0x82ee]
                    r.set(Reg::Di, 33540);                                              // 7BB7 mov di, 0x8304
                    push_ds_di(h, &mut r)                                               // 7BBA push ds; 7BBB push di
                })?;
                (r, _) = lcall(cx, r, "0791:90C5", 4, "0791:7BC0", true).await?;          // 7BBD call 0x90c5
                cx.with(|h| push_arg(h, &mut r))?;                                      // 7BC0 les di, ptr [bp + 6]; 7BC3 push es; 7BC4 push di
                (r, _) = lcall(cx, r, "0791:2974", 2, "0791:7BC9", true).await?;          // 7BC6 call 0x2974
                cx.with(|h| -> Res<(), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7BC9 push ax
                    r.push(h, ax)?;
                    les_bp(h, &mut r, 6)?;                                              // 7BCA les di, ptr [bp + 6]
                    let es = get(h, &mut r, Reg::Es)?;                                  // 7BCD push word ptr es:[di + 0xd]
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = rd(h, &mut r, es, di as i64 + 0xd, 16)?;
                    r.push(h, v)
                })?;
                (r, _) = lcall(cx, r, "0791:7B24", 2, "0791:7BD4", false).await?;         // 7BD1 call 0x7b24
                cx.with(|h| -> Res<(), H> {
                    les_bp(h, &mut r, 6)?;                                              // 7BD4 les di, ptr [bp + 6]
                    mov_al_es_di(h, &mut r, 6)?;                                        // 7BD7 mov al, byte ptr es:[di + 6]
                    z = xor_ah_ah(h, &mut r)?;                                          // 7BDB xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7BDD push ax
                    r.push(h, ax)
                })?;
                (r, _) = lcall(cx, r, "0791:7881", 1, "0791:7BE1", false).await?;         // 7BDE call 0x7881
                cx.with(|h| -> Res<(), H> {
                    let ds = h.ds() as u32;
                    let a = rd(h, &mut r, ds, 0x8321, 16)?;                             // 7BE1 cmp word ptr [0x8321], 5
                    let f = cmp(a, 5, 16);
                    (z, unsigned) = (f.z, f.unsigned);
                    Ok(())
                })?;
                pc = if unsigned >= 0 { 0x7BEC } else { 0x7BE8 };                       // 7BE6 jae 0x7bec
            }
            0x7BE8 => {
                z = cx.with(|h| {
                    let ds = h.ds() as u32;
                    inc_word(h, &mut r, ds, 0x8321, "0791:7BE8")                        // 7BE8 inc word ptr [0x8321]
                })?;
                pc = 0x7BEC;
            }
            0x7BEC => {
                cx.with(|h| -> Res<(), H> {
                    r.set(Reg::Di, 33540);                                              // 7BEC mov di, 0x8304
                    push_ds_di(h, &mut r)                                               // 7BEF push ds; 7BF0 push di
                })?;
                (r, _) = lcall(cx, r, "0791:9079", 2, "0791:7BF5", true).await?;          // 7BF2 call 0x9079
                cx.with(|h| -> Res<(), H> {
                    set_push_ax(h, &mut r, 0xfffe)?;                                    // 7BF5 mov ax, 0xfffe; 7BF8 push ax
                    al_push_ax(h, &mut r, 1)?;                                          // 7BF9 mov al, 1; 7BFB push ax
                    push_arg(h, &mut r)                                                 // 7BFC les di, ptr [bp + 6]; 7BFF push es; 7C00 push di
                })?;
                (r, _) = lcall(cx, r, "0791:7CC5", 4, "0791:7C05", true).await?;          // 7C02 call 0x7cc5
                cx.with(|h| store_local(h, &mut r, -2, 16, 1, "0791:7C05"))?;           // 7C05 mov word ptr [bp - 2], 1
                pc = 0x7C0F;                                                            // 7C0A jmp 0x7c0f
            }
            0x7C0C => {
                z = cx.with(|h| -> Res<bool, H> {
                    let ss = r.ss(h)? as u32;                                           // 7C0C inc word ptr [bp - 2]
                    let bp = get(h, &mut r, Reg::Bp)?;
                    inc_word(h, &mut r, ss, bp as i64 - 2, "0791:7C0C")
                })?;
                pc = 0x7C0F;
            }
            0x7C0F => {
                cx.with(|h| push_arg(h, &mut r))?;                                      // 7C0F les di, ptr [bp + 6]; 7C12 push es; 7C13 push di
                (r, _) = lcall(cx, r, "0791:2974", 2, "0791:7C18", true).await?;          // 7C15 call 0x2974
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // 7C18 or al, al
                pc = if z { 0x7C20 } else { 0x7C1C };                                   // 7C1A je 0x7c20
            }
            0x7C1C => {
                cx.with(|h| put_al(h, &mut r, 0))?;                                     // 7C1C mov al, 0
                pc = 0x7C22;                                                            // 7C1E jmp 0x7c22
            }
            0x7C20 => {
                cx.with(|h| put_al(h, &mut r, 1))?;                                     // 7C20 mov al, 1
                pc = 0x7C22;
            }
            0x7C22 => {
                cx.with(|h| -> Res<(), H> {
                    cwde(h, &mut r)?;                                                   // 7C22 cwde
                    mov_di_ax(h, &mut r)?;                                              // 7C23 mov di, ax
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7C25 mov al, byte ptr [di + 0x668]
                    let di = get(h, &mut r, Reg::Di)?;
                    let ds = h.ds() as u32;
                    let b = rd(h, &mut r, ds, di as i64 + 0x668, 8)?;
                    r.set(Reg::Ax, (ax & 0xFF00) | (b & 0xFF));
                    z = xor_ah_ah(h, &mut r)?;                                          // 7C29 xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7C2B add ax, word ptr [bp - 2]
                    let v = (ax + local16(h, &mut r, -2)?) & M16;
                    r.set(Reg::Ax, v);
                    z = v == 0;
                    mul_by(h, &mut r, 22)?;                                             // 7C2E mov dx, 0x16; 7C31 mul dx
                    mov_di_ax(h, &mut r)?;                                              // 7C33 mov di, ax
                    z = add_di(h, &mut r, 33000)?;                                      // 7C35 add di, 0x80e8
                    mov_local_reg(h, &mut r, -10, Reg::Di, "0791:7C39")?;               // 7C39 mov word ptr [bp - 0xa], di
                    let ss = r.ss(h)? as u32;                                           // 7C3C mov word ptr [bp - 8], ds
                    let bp = get(h, &mut r, Reg::Bp)?;
                    wr(h, &mut r, ss, bp as i64 - 8, 16, ds, "0791:7C3C")?;
                    les_bp(h, &mut r, -10)?;                                            // 7C3F les di, ptr [bp - 0xa]
                    push_es_di(h, &mut r)                                               // 7C42 push es; 7C43 push di
                })?;
                (r, _) = lcall(cx, r, "0791:2956", 2, "0791:7C48", true).await?;          // 7C45 call 0x2956
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // 7C48 or al, al
                pc = if !z { 0x7C5C } else { 0x7C4C };                                  // 7C4A jne 0x7c5c
            }
            0x7C4C => {
                cx.with(|h| -> Res<(), H> {
                    set_push_ax(h, &mut r, 2)?;                                         // 7C4C mov ax, 2; 7C4F push ax
                    al_push_ax(h, &mut r, 0)?;                                          // 7C50 mov al, 0; 7C52 push ax
                    les_bp(h, &mut r, -10)?;                                            // 7C53 les di, ptr [bp - 0xa]
                    push_es_di(h, &mut r)                                               // 7C56 push es; 7C57 push di
                })?;
                (r, _) = lcall(cx, r, "0791:7CC5", 4, "0791:7C5C", true).await?;          // 7C59 call 0x7cc5
                pc = 0x7C5C;
            }
            0x7C5C => {
                cx.with(|h| -> Res<(), H> {
                    let a = local16(h, &mut r, -2)?;                                    // 7C5C cmp word ptr [bp - 2], 0xb
                    z = cmp(a, 11, 16).z;
                    Ok(())
                })?;
                pc = if !z { 0x7C0C } else { 0x7C62 };                                  // 7C60 jne 0x7c0c
            }
            0x7C62 => {
                cx.with(|h| -> Res<(), H> {
                    les_bp(h, &mut r, 6)?;                                              // 7C62 les di, ptr [bp + 6]
                    mov_ax_es_di(h, &mut r, 0xd)?;                                      // 7C65 mov ax, word ptr es:[di + 0xd]
                    mul_by(h, &mut r, 20)?;                                             // 7C69 mov dx, 0x14; 7C6C mul dx
                    les_ds(h, &mut r, 0xa91b)?;                                         // 7C6E les di, ptr [0xa91b]
                    z = add_di_ax(h, &mut r)?;                                          // 7C72 add di, ax
                    mov_local_reg(h, &mut r, -10, Reg::Di, "0791:7C74")?;               // 7C74 mov word ptr [bp - 0xa], di
                    mov_local_reg(h, &mut r, -8, Reg::Es, "0791:7C77")?;                // 7C77 mov word ptr [bp - 8], es
                    z = record_byte(h, &mut r)?;                                        // 7C7A les di, ptr [bp - 0xa]; 7C7D mov al, es:[di]; 7C80 xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7C82 push ax
                    r.push(h, ax)
                })?;
                (r, _) = lcall(cx, r, "1771:0B77", 1, "0791:7C88", true).await?;          // 7C83 call far 1771:0B77
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // 7C88 or al, al
                pc = if !z { 0x7CB0 } else { 0x7C8C };                                  // 7C8A jne 0x7cb0
            }
            0x7C8C => {
                cx.with(|h| -> Res<(), H> {
                    z = record_byte(h, &mut r)?;                                        // 7C8C les di, ptr [bp - 0xa]; 7C8F mov al, es:[di]; 7C92 xor ah, ah
                    mul_by(h, &mut r, 191)?;                                            // 7C94 mov dx, 0xbf; 7C97 mul dx
                    les_ds(h, &mut r, 0xa917)?;                                         // 7C99 les di, ptr [0xa917]
                    z = add_di_ax(h, &mut r)?;                                          // 7C9D add di, ax
                    push_es_di(h, &mut r)?;                                             // 7C9F push es; 7CA0 push di
                    les_bp(h, &mut r, 6)?;                                              // 7CA1 les di, ptr [bp + 6]
                    mov_al_es_di(h, &mut r, 6)?;                                        // 7CA4 mov al, byte ptr es:[di + 6]
                    z = xor_ah_ah(h, &mut r)?;                                          // 7CA8 xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // 7CAA push ax
                    r.push(h, ax)
                })?;
                (r, _) = lcall(cx, r, "0791:C48D", 3, "0791:7CAE", false).await?;         // 7CAB call 0xc48d
                pc = 0x7CBF;                                                            // 7CAE jmp 0x7cbf
            }
            0x7CB0 => {
                cx.with(|h| -> Res<(), H> {
                    les_bp(h, &mut r, -10)?;                                            // 7CB0 les di, ptr [bp - 0xa]
                    let es = get(h, &mut r, Reg::Es)?;                                  // 7CB3 cmp byte ptr es:[di + 6], 0
                    let di = get(h, &mut r, Reg::Di)?;
                    let a = rd(h, &mut r, es, di as i64 + 6, 8)?;
                    z = cmp(a, 0, 8).z;
                    Ok(())
                })?;
                pc = if !z { 0x7CBF } else { 0x7CBA };                                  // 7CB8 jne 0x7cbf
            }
            0x7CBA => {
                cx.with(|h| -> Res<(), H> {
                    let ds = h.ds() as u32;
                    wr(h, &mut r, ds, 0x9b40, 8, 1, "0791:7CBA")                        // 7CBA mov byte ptr [0x9b40], 1
                })?;
                pc = 0x7CBF;
            }
            0x7CBF => {
                return cx.with(|h| -> Res<Value, H> {
                    let bp = get(h, &mut r, Reg::Bp)?;                                  // 7CBF mov sp, bp
                    r.set(Reg::Sp, bp);
                    let v = pop_w(h, &mut r)?;                                          // 7CC1 pop bp
                    r.set(Reg::Bp, v);
                    finish(h, &mut r)                                                   // 7CC2 retf 4
                });
            }
            _ => panic!("7B77: no block {pc:#X}"),
        }
    }
}
