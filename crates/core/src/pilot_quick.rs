//! T41, the long-routine pilot: `quick.listing_0791_D5C1` (`ret 2`, 444 Python lines, 13 guest-call sites). A listing-faithful port: a `pc`
//! loop over the basic blocks, one Python statement per original instruction, and each Rust statement here follows the Python statement
//! (`# D5C1 push bp`...) it translates, with the registers read in the order the Python expression reads them.
use crate::frame::{Cx, Machine, Value};
use crate::host::Reg;
use crate::idiom::*;
use crate::listing::*;
use crate::mem::M16;
use crate::regs::Regs;

pub const LISTING_D5C1: &str = "0791:D5C1";

pub async fn listing_d5c1<H: Machine>(cx: &Cx<H>) -> Res<Value, H> {
    let mut r = Regs::new(false);
    let mut pc: u32 = 0xD5C1;
    let (mut z, mut unsigned, mut signed) = (false, 0i64, 0i64);
    loop {
        match pc {
            0xD5C1 => {
                cx.with(|h| -> Res<(), H> {
                    let bp = get(h, &mut r, Reg::Bp)?;                                  // D5C1 push bp
                    r.push(h, bp)?;
                    let sp = get(h, &mut r, Reg::Sp)?;                                  // D5C2 mov bp, sp
                    r.set(Reg::Bp, sp);
                    let sp = get(h, &mut r, Reg::Sp)?;                                  // D5C4 sub sp, 0xa
                    let v = sp.wrapping_sub(10) & M16;
                    r.set(Reg::Sp, v);
                    z = v == 0;
                    mov_push_ax(h, &mut r, 10)                                          // D5C7 mov ax, 0xa; D5CA push ax
                })?;
                (r, _) = lcall(cx, r, "214B:06B1", 1, "0791:D5D0", true).await?;          // D5CB call far 214B:06B1
                cx.with(|h| -> Res<(), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D5D0 inc ax
                    let v = (ax + 1) & M16;
                    r.set(Reg::Ax, v);
                    z = v == 0;
                    let ss = r.ss(h)? as u32;                                           // D5D1 mov word ptr [bp - 3], ax
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let ax = get(h, &mut r, Reg::Ax)?;
                    wr(h, &mut r, ss, bp as i64 - 3, 16, ax, "0791:D5D1")?;
                    let ss = r.ss(h)? as u32;                                           // D5D4 mov di, word ptr [bp - 3]
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let v = rd(h, &mut r, ss, bp as i64 - 3, 16)?;
                    r.set(Reg::Di, v);
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D5D7 mov al, byte ptr [di + 0xa90]
                    let di = get(h, &mut r, Reg::Di)?;
                    let ds = h.ds() as u32;
                    let b = rd(h, &mut r, ds, di as i64 + 0xa90, 8)?;
                    r.set(Reg::Ax, (ax & 0xFF00) | (b & 0xFF));
                    z = xor_ah_ah(h, &mut r)?;                                          // D5DB xor ah, ah
                    let ss = r.ss(h)? as u32;                                           // D5DD mov word ptr [bp - 5], ax
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let ax = get(h, &mut r, Reg::Ax)?;
                    wr(h, &mut r, ss, bp as i64 - 5, 16, ax, "0791:D5DD")?;
                    let ss = r.ss(h)? as u32;                                           // D5E0 mov byte ptr [bp - 1], 0
                    let bp = get(h, &mut r, Reg::Bp)?;
                    wr(h, &mut r, ss, bp as i64 - 1, 8, 0, "0791:D5E0")
                })?;
                pc = 0xD5E9;                                                            // D5E4 jmp 0xd5e9
            }
            0xD5E6 => {
                cx.with(|h| -> Res<(), H> {
                    let v = (local8(h, &mut r, -1)? + 1) & 255;                         // D5E6 inc byte ptr [bp - 1]
                    let ss = r.ss(h)? as u32;
                    let bp = get(h, &mut r, Reg::Bp)?;
                    wr(h, &mut r, ss, bp as i64 - 1, 8, v, "0791:D5E6")?;
                    z = v == 0;
                    Ok(())
                })?;
                pc = 0xD5E9;
            }
            0xD5E9 => {
                cx.with(|h| -> Res<(), H> {
                    mov_al_bp(h, &mut r, -1)?;                                          // D5E9 mov al, byte ptr [bp - 1]
                    cwde(h, &mut r)?;                                                   // D5EC cwde
                    mov_di_ax(h, &mut r)?;                                              // D5ED mov di, ax
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D5EF mov al, byte ptr [di + 0x668]
                    let di = get(h, &mut r, Reg::Di)?;
                    let ds = h.ds() as u32;
                    let b = rd(h, &mut r, ds, di as i64 + 0x668, 8)?;
                    r.set(Reg::Ax, (ax & 0xFF00) | (b & 0xFF));
                    z = xor_ah_ah(h, &mut r)?;                                          // D5F3 xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D5F5 mov dx, ax
                    r.set(Reg::Dx, ax);
                    mov_al_bp(h, &mut r, -1)?;                                          // D5F7 mov al, byte ptr [bp - 1]
                    cwde(h, &mut r)?;                                                   // D5FA cwde
                    mov_di_ax(h, &mut r)?;                                              // D5FB mov di, ax
                    z = shl_di(h, &mut r)?;                                             // D5FD shl di, 1
                    let ss = r.ss(h)? as u32;                                           // D5FF add word ptr [bp + di - 5], dx
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    let old = rd(h, &mut r, ss, bp as i64 + di as i64 - 5, 16)?;
                    let dx = get(h, &mut r, Reg::Dx)?;
                    let v = (old + dx) & M16;
                    wr(h, &mut r, ss, bp as i64 + di as i64 - 5, 16, v, "0791:D5FF")?;
                    z = v == 0;
                    let a = local8(h, &mut r, -1)?;                                     // D602 cmp byte ptr [bp - 1], 1
                    let f = cmp(a, 1, 8);
                    (z, unsigned, signed) = (f.z, f.unsigned, f.signed);
                    Ok(())
                })?;
                pc = if !z { 0xD5E6 } else { 0xD608 };                                  // D606 jne 0xd5e6
            }
            0xD608 => {
                cx.with(|h| -> Res<(), H> {
                    let ss = r.ss(h)? as u32;                                           // D608 mov ax, word ptr [bp - 3]
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let v = rd(h, &mut r, ss, bp as i64 - 3, 16)?;
                    r.set(Reg::Ax, v);
                    r.set(Reg::Dx, 22);                                                 // D60B mov dx, 0x16
                    mul_dx(h, &mut r)?;                                                 // D60E mul dx
                    mov_di_ax(h, &mut r)?;                                              // D610 mov di, ax
                    z = add_di(h, &mut r, 33000)?;                                      // D612 add di, 0x80e8
                    push_ds_di(h, &mut r)                                               // D616 push ds; D617 push di
                })?;
                (r, _) = lcall(cx, r, "0791:2956", 2, "0791:D61C", true).await?;          // D619 call 0x12956
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // D61C or al, al
                pc = if z { 0xD623 } else { 0xD620 };                                   // D61E je 0xd623
            }
            0xD620 => pc = 0xD72D,                                                      // D620 jmp 0xd72d
            0xD623 => {
                cx.with(|h| -> Res<(), H> {
                    let ss = r.ss(h)? as u32;                                           // D623 mov ax, word ptr [bp - 5]
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let v = rd(h, &mut r, ss, bp as i64 - 5, 16)?;
                    r.set(Reg::Ax, v);
                    r.set(Reg::Dx, 22);                                                 // D626 mov dx, 0x16
                    mul_dx(h, &mut r)?;                                                 // D629 mul dx
                    mov_di_ax(h, &mut r)?;                                              // D62B mov di, ax
                    z = add_di(h, &mut r, 33000)?;                                      // D62D add di, 0x80e8
                    push_ds_di(h, &mut r)                                               // D631 push ds; D632 push di
                })?;
                (r, _) = lcall(cx, r, "0791:2956", 2, "0791:D637", true).await?;          // D634 call 0x12956
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // D637 or al, al
                pc = if z { 0xD63E } else { 0xD63B };                                   // D639 je 0xd63e
            }
            0xD63B => pc = 0xD72D,                                                      // D63B jmp 0xd72d
            0xD63E => {
                (r, _) = lcall(cx, r, "214B:06FA", 0, "0791:D643", true).await?;          // D63E call far 214B:06FA
                cx.with(|h| -> Res<(), H> {
                    let ss = r.ss(h)? as u32;                                           // D643 mov byte ptr [bp - 1], al
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let ax = get(h, &mut r, Reg::Ax)?;
                    wr(h, &mut r, ss, bp as i64 - 1, 8, ax & 255, "0791:D643")?;
                    mov_al_bp(h, &mut r, -1)?;                                          // D646 mov al, byte ptr [bp - 1]
                    cwde(h, &mut r)?;                                                   // D649 cwde
                    mov_di_ax(h, &mut r)?;                                              // D64A mov di, ax
                    z = shl_di(h, &mut r)?;                                             // D64C shl di, 1
                    mov_ax_bp_di(h, &mut r, -5)?;                                       // D64E mov ax, word ptr [bp + di - 5]
                    r.set(Reg::Dx, 22);                                                 // D651 mov dx, 0x16
                    mul_dx(h, &mut r)?;                                                 // D654 mul dx
                    mov_di_ax(h, &mut r)?;                                              // D656 mov di, ax
                    z = add_di(h, &mut r, 33000)?;                                      // D658 add di, 0x80e8
                    let ss = r.ss(h)? as u32;                                           // D65C mov word ptr [bp - 9], di
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let di = get(h, &mut r, Reg::Di)?;
                    wr(h, &mut r, ss, bp as i64 - 9, 16, di, "0791:D65C")?;
                    let ss = r.ss(h)? as u32;                                           // D65F mov word ptr [bp - 7], ds
                    let bp = get(h, &mut r, Reg::Bp)?;
                    let ds = h.ds() as u32;
                    wr(h, &mut r, ss, bp as i64 - 7, 16, ds, "0791:D65F")?;
                    mov_push_ax(h, &mut r, 10)?;                                        // D662 mov ax, 0xa; D665 push ax
                    let a = local8(h, &mut r, -1)?;                                     // D666 cmp byte ptr [bp - 1], 0
                    let f = cmp(a, 0, 8);
                    (z, unsigned, signed) = (f.z, f.unsigned, f.signed);
                    Ok(())
                })?;
                pc = if z { 0xD670 } else { 0xD66C };                                   // D66A je 0xd670
            }
            0xD66C => {
                cx.with(|h| put_al(h, &mut r, 0))?;                                     // D66C mov al, 0
                pc = 0xD672;                                                            // D66E jmp 0xd672
            }
            0xD670 => {
                cx.with(|h| put_al(h, &mut r, 1))?;                                     // D670 mov al, 1
                pc = 0xD672;
            }
            0xD672 => {
                cx.with(|h| -> Res<(), H> {
                    cwde(h, &mut r)?;                                                   // D672 cwde
                    mov_di_ax(h, &mut r)?;                                              // D673 mov di, ax
                    z = shl_di(h, &mut r)?;                                             // D675 shl di, 1
                    mov_ax_bp_di(h, &mut r, -5)?;                                       // D677 mov ax, word ptr [bp + di - 5]
                    r.set(Reg::Dx, 22);                                                 // D67A mov dx, 0x16
                    mul_dx(h, &mut r)?;                                                 // D67D mul dx
                    mov_di_ax(h, &mut r)?;                                              // D67F mov di, ax
                    z = add_di(h, &mut r, 33000)?;                                      // D681 add di, 0x80e8
                    push_ds_di(h, &mut r)                                               // D685 push ds; D686 push di
                })?;
                (r, _) = lcall(cx, r, "0791:278A", 3, "0791:D68B", true).await?;          // D688 call 0x1278a
                cx.with(|h| -> Res<(), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D68B push ax
                    r.push(h, ax)?;
                    mov_push_ax(h, &mut r, 3)?;                                         // D68C mov ax, 3; D68F push ax
                    let bp = get(h, &mut r, Reg::Bp)?;                                  // D690 les di, ptr [bp - 9]
                    let off = bp as i64 - 9;
                    let seg = r.ss(h)? as u32;
                    les(h, &mut r, seg, off)?;
                    let es = get(h, &mut r, Reg::Es)?;                                  // D693 push es
                    r.push(h, es)?;
                    let di = get(h, &mut r, Reg::Di)?;                                  // D694 push di
                    r.push(h, di)
                })?;
                (r, _) = lcall(cx, r, "0791:278A", 3, "0791:D699", true).await?;          // D696 call 0x1278a
                cx.with(|h| -> Res<(), H> {
                    let v = pop_w(h, &mut r)?;                                          // D699 pop dx
                    r.set(Reg::Dx, v);
                    let a = get(h, &mut r, Reg::Ax)?;                                   // D69A cmp ax, dx
                    let b = get(h, &mut r, Reg::Dx)?;
                    let f = cmp(a, b, 16);
                    (z, unsigned, signed) = (f.z, f.unsigned, f.signed);
                    Ok(())
                })?;
                pc = if unsigned < 0 { 0xD6A1 } else { 0xD69E };                        // D69C jb 0xd6a1
            }
            0xD69E => pc = 0xD72D,                                                      // D69E jmp 0xd72d
            0xD6A1 => {
                cx.with(|h| -> Res<(), H> {
                    mov_push_ax(h, &mut r, 4)?;                                         // D6A1 mov ax, 4; D6A4 push ax
                    les_bp(h, &mut r, -9)?;                                             // D6A5 les di, ptr [bp - 9]
                    let es = get(h, &mut r, Reg::Es)?;                                  // D6A8 push es
                    r.push(h, es)?;
                    let di = get(h, &mut r, Reg::Di)?;                                  // D6A9 push di
                    r.push(h, di)
                })?;
                (r, _) = lcall(cx, r, "0791:26D7", 3, "0791:D6AE", true).await?;          // D6AB call 0x126d7
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // D6AE or al, al
                pc = if !z { 0xD6BF } else { 0xD6B2 };                                  // D6B0 jne 0xd6bf
            }
            0xD6B2 => {
                cx.with(|h| mov_push_ax(h, &mut r, 20))?;                               // D6B2 mov ax, 0x14; D6B5 push ax
                (r, _) = lcall(cx, r, "214B:06D0", 1, "0791:D6BB", true).await?;          // D6B6 call far 214B:06D0
                z = cx.with(|h| or_al_al(h, &mut r))?;                                  // D6BB or al, al
                pc = if z { 0xD72D } else { 0xD6BF };                                   // D6BD je 0xd72d
            }
            0xD6BF => {
                cx.with(|h| -> Res<(), H> {
                    let a = local8(h, &mut r, -1)?;                                     // D6BF cmp byte ptr [bp - 1], 0
                    let f = cmp(a, 0, 8);
                    (z, unsigned, signed) = (f.z, f.unsigned, f.signed);
                    Ok(())
                })?;
                pc = if z { 0xD6C9 } else { 0xD6C5 };                                   // D6C3 je 0xd6c9
            }
            0xD6C5 => {
                cx.with(|h| put_al(h, &mut r, 0))?;                                     // D6C5 mov al, 0
                pc = 0xD6CB;                                                            // D6C7 jmp 0xd6cb
            }
            0xD6C9 => {
                cx.with(|h| put_al(h, &mut r, 1))?;                                     // D6C9 mov al, 1
                pc = 0xD6CB;
            }
            0xD6CB => {
                cx.with(|h| -> Res<(), H> {
                    cwde(h, &mut r)?;                                                   // D6CB cwde
                    mov_di_ax(h, &mut r)?;                                              // D6CC mov di, ax
                    z = shl_di(h, &mut r)?;                                             // D6CE shl di, 1
                    mov_ax_bp_di(h, &mut r, -5)?;                                       // D6D0 mov ax, word ptr [bp + di - 5]
                    r.set(Reg::Dx, 22);                                                 // D6D3 mov dx, 0x16
                    mul_dx(h, &mut r)?;                                                 // D6D6 mul dx
                    mov_di_ax(h, &mut r)?;                                              // D6D8 mov di, ax
                    let di = get(h, &mut r, Reg::Di)?;                                  // D6DA push word ptr [di - 0x7f0b]
                    let ds = h.ds() as u32;
                    let v = rd(h, &mut r, ds, di as i64 - 0x7f0b, 16)?;
                    r.push(h, v)
                })?;
                (r, _) = lcall(cx, r, "1771:2FFB", 1, "0791:D6E3", true).await?;          // D6DE call far 1771:2FFB
                cx.with(|h| -> Res<(), H> {
                    z = xor_ah_ah(h, &mut r)?;                                          // D6E3 xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D6E5 push ax
                    r.push(h, ax)
                })?;
                (r, _) = lcall(cx, r, "214B:06B1", 1, "0791:D6EB", true).await?;          // D6E6 call far 214B:06B1
                cx.with(|h| -> Res<(), H> {
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D6EB push ax
                    r.push(h, ax)?;
                    les_bp(h, &mut r, -9)?;                                             // D6EC les di, ptr [bp - 9]
                    let es = get(h, &mut r, Reg::Es)?;                                  // D6EF push word ptr es:[di + 0xd]
                    let di = get(h, &mut r, Reg::Di)?;
                    let v = rd(h, &mut r, es, di as i64 + 0xd, 16)?;
                    r.push(h, v)
                })?;
                (r, _) = lcall(cx, r, "1771:2FFB", 1, "0791:D6F8", true).await?;          // D6F3 call far 1771:2FFB
                cx.with(|h| -> Res<(), H> {
                    z = xor_ah_ah(h, &mut r)?;                                          // D6F8 xor ah, ah
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D6FA push ax
                    r.push(h, ax)
                })?;
                (r, _) = lcall(cx, r, "214B:06B1", 1, "0791:D700", true).await?;          // D6FB call far 214B:06B1
                cx.with(|h| -> Res<(), H> {
                    let v = pop_w(h, &mut r)?;                                          // D700 pop dx
                    r.set(Reg::Dx, v);
                    let a = get(h, &mut r, Reg::Ax)?;                                   // D701 cmp ax, dx
                    let b = get(h, &mut r, Reg::Dx)?;
                    let f = cmp(a, b, 16);
                    (z, unsigned, signed) = (f.z, f.unsigned, f.signed);
                    Ok(())
                })?;
                pc = if signed <= 0 { 0xD72D } else { 0xD705 };                         // D703 jle 0xd72d
            }
            0xD705 => {
                cx.with(|h| -> Res<(), H> {
                    mov_al_bp(h, &mut r, -1)?;                                          // D705 mov al, byte ptr [bp - 1]
                    cwde(h, &mut r)?;                                                   // D708 cwde
                    mov_di_ax(h, &mut r)?;                                              // D709 mov di, ax
                    z = shl_di(h, &mut r)?;                                             // D70B shl di, 1
                    mov_al_bp_di(h, &mut r, -5)?;                                       // D70D mov al, byte ptr [bp + di - 5]
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D710 mov byte ptr [0x830c], al
                    let ds = h.ds() as u32;
                    wr(h, &mut r, ds, 0x830c, 8, ax & 255, "0791:D710")?;
                    let a = local8(h, &mut r, -1)?;                                     // D713 cmp byte ptr [bp - 1], 0
                    let f = cmp(a, 0, 8);
                    (z, unsigned, signed) = (f.z, f.unsigned, f.signed);
                    Ok(())
                })?;
                pc = if z { 0xD71D } else { 0xD719 };                                   // D717 je 0xd71d
            }
            0xD719 => {
                cx.with(|h| put_al(h, &mut r, 0))?;                                     // D719 mov al, 0
                pc = 0xD71F;                                                            // D71B jmp 0xd71f
            }
            0xD71D => {
                cx.with(|h| put_al(h, &mut r, 1))?;                                     // D71D mov al, 1
                pc = 0xD71F;
            }
            0xD71F => {
                cx.with(|h| -> Res<(), H> {
                    cwde(h, &mut r)?;                                                   // D71F cwde
                    mov_di_ax(h, &mut r)?;                                              // D720 mov di, ax
                    z = shl_di(h, &mut r)?;                                             // D722 shl di, 1
                    mov_al_bp_di(h, &mut r, -5)?;                                       // D724 mov al, byte ptr [bp + di - 5]
                    let ax = get(h, &mut r, Reg::Ax)?;                                  // D727 mov byte ptr [0x830b], al
                    let ds = h.ds() as u32;
                    wr(h, &mut r, ds, 0x830b, 8, ax & 255, "0791:D727")
                })?;
                (r, _) = lcall(cx, r, "0791:7EEF", 0, "0791:D72D", false).await?;         // D72A call 0x7eef
                pc = 0xD72D;
            }
            0xD72D => {
                return cx.with(|h| -> Res<Value, H> {
                    let bp = get(h, &mut r, Reg::Bp)?;                                  // D72D mov sp, bp
                    r.set(Reg::Sp, bp);
                    let v = pop_w(h, &mut r)?;                                          // D72F pop bp
                    r.set(Reg::Bp, v);
                    finish(h, &mut r)                                                   // D730 ret 2
                });
            }
            _ => panic!("D5C1: no block {pc:#X}"),
        }
    }
}
