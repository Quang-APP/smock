# Hướng dẫn Smock

Tên Smock chỉ là tên tạm, đổi lúc nào cũng được.

## Cài

**Linux:** giải nén `smock-…-linux-x86_64.tar.gz`, mở terminal trong thư mục đó, chạy `./install.sh`. App hiện trong menu ứng dụng. Cập nhật thì làm y vậy với bản mới. Gỡ: `./install.sh --remove`.

**Windows:** chạy `smock-…-windows-x64-setup.exe`. App chưa ký số nên Windows có thể báo màn hình xanh SmartScreen: bấm **More info** rồi **Run anyway**.

Đổi sang tiếng Việt: bánh răng ở góc trên bên phải, mục **Language**.

## Từ model Blender xong tới nhân vật trong Godot

Bạn mới làm texture cứ theo đúng thứ tự này.

1. **Cài nút vào Blender, chỉ một lần.** Trong Smock bấm **Blender** ở góc trên, rồi **Add to Blender**. Mở lại Blender nếu nó đang chạy.
2. **Gửi nhân vật.** Trong Blender chọn các phần của nhân vật (kéo khung chọn hết cũng được), bấm **Paint in Smock** ở góc trên bên phải khung 3D. Smock tự mở. Model chưa có UV thì Smock tự trải, bạn không cần làm gì.
3. **Đổ màu nền.** Phím `G`, chọn màu, bấm vào từng phần. **Part** đổ cả khối, **Face** đổ một mặt.
4. **Vẽ chi tiết.** Phím `B`, vẽ thẳng lên model. Bật đối xứng bằng phím `H` để hai bên giống nhau. Nút dưới của bút hoặc chuột phải để xoay model.
5. **Thêm chất liệu nếu muốn.** Bấm **Material** bên phải, chọn Knit, Gold, Leather… App tạo layer mới, vẽ hoặc đổ màu lên đó là ra chất liệu đó.
6. **Mắt, miệng, logo.** Phím `K`, chọn sticker rồi bấm lên mặt. Kéo góc để phóng to, kéo giữa để dời.
7. **Làm khe tối cho có khối.** Nút hình hộp phía trên, chọn **Shade creases**. Bóng nằm ở layer riêng, giảm **Opacity** nếu thấy đậm.
8. **Nhìn bên Blender.** Vẽ tới đâu Blender hiện tới đó. Bạn sửa hình bên Blender thì bên này đổi theo và nét vẽ vẫn giữ.
9. **Lưu.** `Ctrl+S` trong Smock để giữ layer, và lưu file Blender như thường.
10. **Sang Godot.** Làm xương và chuyển động trong Blender như mọi khi, rồi **File → Export → glTF 2.0 (.glb)**, kéo file .glb vào dự án Godot. Màu, độ bóng, độ nổi đi theo hết.

Không cần xương thì bấm **Export** trong Smock, kéo file `…_painted.glb` vào Godot là xong.

Không dùng nút Blender cũng được: xuất .glb từ Blender, mở trong Smock. Khi bạn xuất đè lên file đó, Smock tự nhận hình mới và giữ nét vẽ.

## Các việc khác

- **Icon, UI trong suốt:** trang đầu chọn **Image**, xuất PNG.
- **Pixel kiểu Minecraft:** trang đầu chọn **Pixel art**. Với model, chọn kiểu pixel khi mở file.
- **Hoa văn lặp liền mạch cho tường, sàn, vải:** trang đầu chọn **Seamless pattern**. Nét chạy qua mép tự nối sang bên kia.
- **Hình vector:** phím `U`. Nhấp đúp vào hình để sửa từng điểm; nhấp đúp lên đường để thêm điểm, lên điểm để bo tròn hoặc làm nhọn. Xuất được SVG. Trong dấu `…` có mục dùng layer đó làm sticker.
- **Xem thử kiểu hoạt hình:** nút mặt trời phía trên, hoặc phím `L`.

## Phím hay dùng

| Phím | Việc |
| --- | --- |
| `B` `E` `S` `G` | Cọ, tẩy, làm nhòe, đổ màu |
| `U` `K` `M` `V` | Hình vector, sticker, chọn vùng, di chuyển |
| `[` `]` hoặc giữ `F` rồi kéo | Cỡ cọ |
| Giữ `Alt` | Lấy màu |
| Giữ `Space` rồi kéo | Dời ảnh |
| `Shift` | Nối thẳng từ nét trước |
| `H` `X` | Đối xứng, đổi hai màu |
| `Tab` | Ẩn hết thanh công cụ |
| `Ctrl+Z` | Hoàn tác |
| `F1` | Xem đủ phím tắt |

## Mã nguồn và GitHub

Giải nén `smock-0.1.1-source.zip` vào chỗ bạn muốn giữ lâu dài, rồi:

```sh
./up.sh
```

(Windows: nhấp đúp `up.cmd`.) Lần đầu nó hỏi tên repo, tạo repo riêng tư và đẩy lên. Lần sau có sửa gì thì chạy lại đúng lệnh đó.

Khi có bản mới, bạn chỉ cần tải file `smock-….bundle` về thư mục Tải xuống rồi chạy `./up.sh`. Nó tự tìm file, hỏi trước khi gộp, giữ lại chỗ bạn đã sửa, rồi đẩy lên.
