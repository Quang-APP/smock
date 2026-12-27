# Giáo án khóa học vẽ

Bài học là chữ thuần trong `stage1.txt`, `stage2.txt`; `stage3.txt`…; thêm bài mới chỉ cần thêm dòng. `later.txt` là các chặng chưa làm.

## Cách dạy, và vì sao
- **Dứt khoát trước, trúng đích sau.** Run tay hết trước, độ chính xác theo sau. Vì vậy bài 3 không chấm điểm cuối.
- **Xem, vẽ đè, đi theo mốc, tự vẽ.** Trợ giúp bớt dần trong từng bài.
- **Nhận xét theo trang, không theo từng nét,** và chỉ một điều mỗi lần: nhận xét liên tục làm người học dựa vào nó. Trong khoảng cho phép thì không nói gì.
- **Tự chấm trước khi app chấm** (`guess=1`): tập cho mắt tự thấy lỗi.
- **Mắt sai nhiều hơn tay:** góc hay bị kéo về góc vuông, nên có bài riêng cho nhìn góc, tỉ lệ, đường bao.
- **Ôn lại sau 1, 3, 7, 16, 35 ngày;** phím tắt cũng vậy.
- **Mỗi bài kết thúc bằng vẽ tự do,** không chấm.
- Khoảng cho phép rộng lúc đầu (1,5 lần) và hẹp dần khi đạt nhiều trang.

## Chặng 1 đến 3
Mục tiêu, bài tập và lời dạy nằm trong `stage1.txt`, `stage2.txt`, `stage3.txt`. Cảnh phối cảnh trong `place.rs` được tính từ không gian thật (mét), rồi mới chiếu lên trang; nét chạy về điểm tụ phải lệch dưới khoảng 3° với nét dài, nới ra với nét ngắn, và nằm đúng chỗ. Mức đạt: ít nhất 6/10 nét đạt và 8/10 nét gần đạt; với hình khối thì không nét nào lệch quá 1,35 lần mức cho phép (góc khoảng 5°, chiều dài khoảng 17%). Không đạt hẳn thì app thêm một trang nữa, không bắt học lại.

## Các chặng sau
| Chặng | Mục tiêu | Bài tập chính | Lỗi hay gặp | Mức đạt |
| --- | --- | --- | --- | --- |
| 4 Sáng tối | Thấy nguồn sáng và khối | Tô 3 rồi 5 độ xám lên khối 3D có đèn, vẽ bóng đổ | Bóng cùng độ với mặt tối, vuốt mờ khắp nơi | Độ xám từng mặt đúng thứ tự, lệch dưới 12% |
| 5 Màu | Phối màu, không khí | Ghép màu theo độ sáng, bảng ít màu, một cảnh ba thời điểm | Màu tươi khắp nơi, quên độ sáng | Đổi sang xám vẫn đọc được; phần đẹp tự soi |
| 6 Nhân vật | Người và sinh vật có dáng, có cảm xúc | Đường dáng, thân từ khối, đầu xoay, mặt, tay | Cứng, đối xứng quá, đầu dán lên cổ | Tỉ lệ đo được; dáng và hồn thì đặt cạnh mẫu, tự soi |
| 7 Vẽ cho game | Đưa vào Godot | Bóng dáng nhỏ, 3 mặt nhân vật, tô low-poly, icon | Chi tiết quá nhỏ, mỗi món một kiểu | Nhận ra ở cỡ 32 px; chạy được trong Godot |

## Thử
`cargo run --profile fast --example course -- /tmp/x walk` đi hết mọi bài với ba kiểu tay (chắc, mới học, kém). `… vi box:3:2:poor` chụp một bước.
Chưa thử: tay người thật với bút Wacom. Mức cho phép có thể phải chỉnh sau vài buổi đầu.
