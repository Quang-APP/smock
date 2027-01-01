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
3. **Đổ màu nền.** Phím `G`, chọn màu, bấm vào từng phần. **Part** đổ cả khối, **Face** đổ một mặt. Nét vẽ còn hở một khe nhỏ cũng không sao: **Close gaps** ở thanh trên coi khe đó như đã kín, kéo lớn hơn nếu màu vẫn tràn.
4. **Vẽ chi tiết.** Phím `B`, vẽ thẳng lên model. Bật đối xứng bằng phím `H` để hai bên giống nhau. Nút dưới của bút hoặc chuột giữa để xoay model.
5. **Thêm chất liệu nếu muốn.** Bấm **Material** bên phải, chọn Knit, Gold, Leather… App tạo layer mới, vẽ hoặc đổ màu lên đó là ra chất liệu đó.
6. **Mắt, miệng, logo.** Phím `K`, chọn sticker rồi bấm lên mặt. Kéo góc để phóng to, kéo giữa để dời.
7. **Làm khe tối cho có khối.** Nút hình hộp phía trên, chọn **Shade creases**. Bóng nằm ở layer riêng, giảm **Opacity** nếu thấy đậm.
8. **Nhìn bên Blender.** Vẽ tới đâu Blender hiện tới đó. Bạn sửa hình bên Blender thì bên này đổi theo và nét vẽ vẫn giữ.
9. **Lưu.** `Ctrl+S` trong Smock để giữ layer, và lưu file Blender như thường.
10. **Sang Godot.** Làm xương và chuyển động trong Blender như mọi khi, rồi **File → Export → glTF 2.0 (.glb)**, kéo file .glb vào dự án Godot. Màu, độ bóng, độ nổi đi theo hết.

Không cần xương thì bấm **Export** trong Smock, kéo file `…_painted.glb` vào Godot là xong.

Không dùng nút Blender cũng được: xuất .glb từ Blender, mở trong Smock. Khi bạn xuất đè lên file đó, Smock tự nhận hình mới và giữ nét vẽ.

## Từ một bản vẽ tới nhân vật cử động trong Godot

Vẽ nhân vật trên một layer cũng được, không cần tách sẵn.

1. **Cắt.** Phím `J` hoặc nút cái kéo. Khoanh quanh một phần, ví dụ cánh tay. Khoanh hơi lệch không sao: app trả phần viền về đúng bên. Cắt từ xa vào gần (cẳng tay trước hay cánh tay trước đều được).
2. **Đặt tên** ngay trên thẻ hiện ra: Head, Upper arm… và trái hay phải. Tay chân tự nằm sau thân, đầu khớp được vẽ tròn sẵn nên xoay không hở. Muốn phần đó nằm trước thì bấm **Front**.
3. **Xem chỗ bị che.** Nút hai vòng tròn cho xem riêng từng layer, thấy chỗ nào cần tô thêm thì tô.
4. **Khớp** là chấm xanh ngọc, kéo để dời. Vẽ sẵn mỗi phần một layer thì mở dấu `…`, chọn **Find joints again**.
5. **Send to Ply.** Ply mở ra với đủ các phần, xương đã dựng theo khớp.
6. Trong Ply bấm **Animate**, tạo hoạt ảnh rồi kéo tay chân. Xong bấm **Send to Godot**, chọn thư mục game.
7. Muốn sửa hình thì cứ vẽ tiếp trong Smock rồi bấm **Send to Ply** lần nữa. Ply tự nhận hình mới, hoạt ảnh giữ nguyên.

## Học vẽ ngay trong Smock

1. Ở trang đầu bấm **Learn to draw** (tiếng Việt: **Học vẽ**), rồi **Start**. Nên đi từ bài 1.
2. Mỗi bài: xem mẫu chạy, vẽ đè, rồi tự vẽ. App chỉ ra đúng một chỗ cần sửa mỗi lần.
3. `Enter` là qua bước tiếp, `Ctrl+Z` bỏ nét vừa vẽ, `Esc` là thoát. Thoát lúc nào cũng được, lần sau học tiếp chỗ đang dở.
4. **Practice** nhắc lại những thứ sắp quên. **Progress** cho xem mình tiến bộ tới đâu.
5. Bài tự vẽ nào thích thì bấm nút tô màu để mang nét sang Smock tô tiếp.

Đủ 7 chặng, 137 bài: nét, hình khối, phối cảnh, sáng tối, màu, nhân vật, rồi đồ họa cho game. Bài nào học rồi ở bản cũ thì bản này vẫn nhớ.

Từ chặng 4 trong bài có thêm đồ để tô: `G` đổ màu, `S` hòa màu, `I` hút màu. Ở bài phối cảnh, `P` bật tắt đường lưới.

Thấy app chấm quá khó hay quá dễ thì nói mình chỉnh.

## Ảnh tham khảo cạnh tranh

1. Trong app tham khảo, mở bảng ảnh rồi bấm nút mở trong Smock. Hoặc trong Smock bấm phím `R` rồi chọn bảng.
2. Bấm vào ảnh là lấy màu ở đúng chỗ đó. Kéo để dời, lăn chuột để phóng to, nhấp đúp để xem riêng một ảnh.
3. Phía trên khung có nút lật ngang, đen trắng (xem sáng tối cho dễ) và lưới.
4. Muốn đồ theo: bấm dấu `…` trên ảnh, chọn **Trace it**. Ảnh nằm mờ dưới nét vẽ, kéo góc để chỉnh cỡ, `Enter` là xong.

File Smock nhớ bảng của nó, lần sau mở là ảnh hiện lại. Ảnh tham khảo và lớp mờ không bao giờ dính vào file xuất. Sửa bảng trong app tham khảo thì Smock tự đổi theo.

## Bảng màu ngay chỗ con trỏ

Bấm nút trên của bút, chuột phải, hoặc phím `C`. Chọn màu xong nó tự đóng. Giữ nút đó rồi kéo thì vẫn là lấy màu trên tranh.

## Cọ

Bấm tên cọ ở thanh phía trên để mở bảng cọ. Cọ xếp theo chỗ dùng trong game, mỗi ô là nét thật của cọ đó, và dòng chữ dưới cùng nói nó hợp để vẽ gì.

- **Cơ bản:** 8 cọ cũ, vẫn là phím `1` đến `8`.
- **Nhân vật:** bút chì, mực khô, màu nước, tóc, lông, gạch bóng.
- **Cảnh vật:** cỏ, lá cây, dây leo, lá thông, hoa, mây, đá, sỏi.
- **Hiệu ứng:** khói, lửa, lấp lánh, đèn neon, tia sét, bong bóng, văng màu.
- **Viền và chất liệu:** có viền sẵn, chấm tròn, đường may, dây thừng, dây xích, mút xốp.

Cọ nào cũng vẽ bằng màu bạn đang chọn. Chấm tròn ở góc ô là màu gợi ý: bấm vào đó thì lấy cọ kèm luôn màu. Nhấn bút mạnh thì hình to hơn. Kéo nhanh hay chậm không đổi khoảng cách giữa các hình; muốn thưa hay dày thì mở nút thanh chỉnh cạnh ô **Độ đậm**, ở đó còn có độ rải, cỡ to nhỏ lẫn lộn và độ sáng tối lẫn lộn. Cọ dùng được trên ảnh phẳng, trên model 3D, với đối xứng và với ảnh lặp liền mạch.

## Soi gương

Bấm `N` hoặc biểu tượng con mắt cạnh nút hoàn tác để nhìn hình như trong gương. Mắt quen hình rồi thì khó thấy chỗ lệch, lật lại là thấy ngay. Chỉ cách nhìn bị lật, hình và file vẫn nguyên. Bấm `N` lần nữa để về như cũ.

## Chuyển sắc

Nhấn **D** hoặc chọn công cụ **Chuyển sắc** cạnh Xô màu. Dùng hai màu đang chọn ở bảng màu (hoặc chọn Mờ dần trong suốt), chọn tuyến tính hay tỏa tròn. Kéo từ điểm đầu đến điểm cuối trên ảnh phẳng; sau khi thả bút có thể kéo lại hai điểm điều khiển để chỉnh hướng, bán kính và vị trí. Giữ Shift để bước góc 45°; nhấn X hoặc nút hoán đổi để đổi màu hai đầu. Nhấn **Enter / Áp dụng** để ghi vào lớp bằng một bước hoàn tác; **Esc / Hủy** bỏ bản nháp mà không đổi ảnh.

Với model 3D, vẽ chuyển sắc trên ô texture phẳng (UV), không phải trực tiếp trên model. Chuyển sắc tôn trọng vùng chọn, khóa alpha, mặt nạ và chế độ hòa trộn của lớp. Khi làm việc trên mặt nạ, điểm đầu dùng giá trị xám đang chọn; điểm cuối điều chỉnh trong Thiết lập chuyển sắc (đen che, trắng hiện). Thanh công cụ luôn hiển thị màu xem trước; với lớp thường trên cùng bạn còn thấy chuyển sắc ngay trên ảnh. Những trường hợp có mặt nạ, vùng chọn hoặc hòa trộn phức tạp hiển thị tay nắm và dải màu xem trước; kết quả tổng hợp đúng khi bấm Áp dụng.

## Đối xứng và phím tắt

- Bấm `H` để bật/tắt đối xứng trái/phải. Trong thanh tùy chọn cọ, mở nút đối xứng để bật trên/dưới hoặc đối xứng xoay.
- Trên ảnh phẳng, kéo các nút màu xanh của đường trục hoặc tâm xoay tới vị trí bạn muốn. Chỉ các nút điều khiển kéo được; vẽ qua đường trục vẫn là vẽ bình thường. Chọn **Đặt lại tâm đối xứng** để về tâm ảnh. Đối xứng trên model 3D vẫn dùng trục của model.
- Di chuột qua nút công cụ để xem tên và phím tắt nếu có. Bấm `F1` để xem bảng phím tắt, `F11` để bật/tắt toàn màn hình.

## Bảng bên phải

**Thuộc tính** ở trên hiển thị màu/chất liệu, điều chỉnh hoặc mặt nạ đang chọn. **Layer** ở dưới luôn giữ vị trí, có cuộn độc lập. Kéo thanh phân cách để chia lại chiều cao hoặc nhấp đúp để đặt lại. Khi chỉnh mặt nạ, dùng nút mũi tên **Về lớp gốc** cạnh hình thu nhỏ ở đầu bảng để quay lại lớp được che mà không cần tìm lại dòng lớp.

Nhấn **Ctrl+Shift+N**, nút **+** hoặc chọn **Lớp mới** trong menu chính/menu ngữ cảnh để thêm lớp ngay trong tài liệu; Ctrl+N vẫn tạo tài liệu mới. **Ctrl+G** tạo nhóm cho lớp chưa có nhóm, **Ctrl+Shift+M** thêm hoặc chỉnh mặt nạ của lớp đang chọn. **Ctrl+M** vẫn gộp lớp xuống. Trong bảng thuộc tính, kéo điểm điều khiển trên dải màu hoặc nhập trực tiếp giá trị ở ô số.

## Nhóm lớp và mặt nạ lớp

- **Nhóm lớp (Layer Group):** chọn một lớp, bấm biểu tượng thư mục cạnh mục **Layers** (Lớp), hoặc mở dấu `…` và chọn **Nhóm lớp mới**. Các lớp mới tạo khi đang chọn một lớp trong nhóm sẽ nằm trong nhóm đó. Nhấp phải lên lớp khác, chọn **Chuyển vào nhóm** và tên nhóm. Bấm mũi tên cạnh tên nhóm để thu gọn/mở, biểu tượng mắt để ẩn/hiện tất cả lớp trong nhóm; dấu `…` của nhóm có **Độ mờ của nhóm**, đổi tên, di chuyển và bỏ nhóm. Bỏ nhóm không xóa các lớp.
- **Dời, phóng, xoay cả nhóm:** bấm tên nhóm để chọn mọi lớp trong nhóm, rồi bấm `V`. Kéo trong khung để dời, kéo góc để phóng, kéo ngay ngoài góc để xoay, `Enter` để xong, `Esc` để bỏ. Mặt nạ, hình vector, sticker phẳng và khớp nối đi theo luôn.
- **Chọn vài lớp không chung nhóm:** giữ `Ctrl` rồi bấm từng lớp, hoặc giữ `Shift` rồi bấm lớp cuối để lấy cả dãy. Bấm `V` để dời cùng lúc, `Ctrl+G` để gom thành một nhóm.
- **Khoá lớp:** đưa chuột lên dòng của lớp rồi bấm ổ khoá, hoặc `Ctrl+L`. Lớp đang khoá thì không vẽ, dời hay xoá được. Dấu `…` của nhóm có **Khoá mọi lớp**.
- **Mặt nạ lớp (Layer Mask):** chọn lớp muốn che một phần, bấm **Thêm mặt nạ lớp** trong dấu `…` (hoặc nút cạnh thư mục). Mặt nạ nằm bên dưới lớp trong danh sách; chọn dòng mặt nạ. Bấm **Che (đen)**, phím `B` và vẽ vào nơi muốn ẩn; bấm **Hiện (trắng)** và vẽ lại để khôi phục, hoặc dùng tẩy `E`. Dùng xám để che một phần, `X` để đảo độ sáng. Bấm mắt của mặt nạ để so sánh trước/sau; nhấp phải và **Xóa mặt nạ lớp** để bỏ mặt nạ. Bấm nút mũi tên **Về lớp gốc** hoặc chọn lại dòng lớp gốc để vẽ màu. Nét gốc không bị xóa bởi mặt nạ.
- Cả 2 tính năng dùng được khi vẽ ảnh 2D và texture 3D; lưu file `.smock` để chỉnh sửa tiếp và xuất ảnh/model theo cách bình thường. File có nhóm hoặc mặt nạ cần Smock 0.4.1 trở lên.

## Lớp điều chỉnh màu (Adjustment Layer)

Bấm nút hình thanh chỉnh (`New adjustment layer` / **Lớp điều chỉnh mới**) trong mục Layers để thêm một trong ba lớp. Lớp mới được đặt ngay phía trên lớp đang chọn; nó điều chỉnh **kết quả màu của các lớp bên dưới**, không sửa nét gốc. Kéo lớp điều chỉnh lên/xuống để chọn những lớp chịu ảnh hưởng, hoặc thêm nhiều lớp điều chỉnh nối tiếp.

- **Sắc độ / Độ bão hòa (Hue / Saturation):** đổi màu sắc và độ đậm màu. Giá trị 0 giữ nguyên.
- **Độ sáng / Độ tương phản (Brightness / Contrast):** nâng/hạ độ sáng và làm chênh lệch sáng tối mạnh hay nhẹ.
- **Mức sáng tối (Levels):** đưa điểm đen và trắng về đúng khoảng mong muốn, dùng gamma để chỉnh vùng trung gian.

Chọn lại lớp điều chỉnh bất cứ lúc nào để chỉnh thông số; nút biểu tượng **Đặt lại điều chỉnh** cạnh tên hiệu ứng đưa các thanh về giá trị trung tính. Bấm mắt để so sánh trước/sau, giảm **Độ mờ điều chỉnh** để giảm hiệu ứng, hoặc dùng biểu tượng **Thêm mặt nạ lớp** cạnh tên hiệu ứng và vẽ đen để che hiệu ứng ở vùng nào đó. Nhóm lớp là nhóm xuyên qua (pass-through), nên lớp điều chỉnh trong nhóm vẫn có thể tác động tới màu tích lũy bên dưới nhóm; dùng mặt nạ để giới hạn chính xác vùng tác động.

Ảnh PNG và màu của texture/model GLB xuất đúng kết quả đã chỉnh. Độ trong suốt, độ bóng/kim loại, độ nổi và các bản đồ chất liệu không bị lớp điều chỉnh màu thay đổi. SVG chỉnh sửa được không thể chứa hiệu ứng màu tích lũy này: tắt lớp điều chỉnh trước khi xuất SVG hoặc xuất PNG để giữ đúng hình thấy trên màn hình. File `.smock` có lớp điều chỉnh cần Smock 0.4.2 trở lên.

## Phối cảnh

1. Phím `P`. Đường ngang là đường chân trời, chấm xanh và cam là hai điểm tụ. Kéo để đổi góc nhìn.
2. Vẽ bằng cọ như thường, nét tự chạy thẳng về điểm tụ hoặc thẳng đứng. Giữ `Ctrl` để vẽ tự do, bấm nút nam châm để tắt hẳn.
3. Bấm hình hộp, trụ, nón, cầu hoặc dốc phía trên để thêm khối. Kéo khối để dời, kéo ô vuông để đổi cỡ, kéo chấm tròn để xoay, `Shift` rồi kéo để nâng lên.
4. Vẽ đè lên khối. Khối và đường kẻ không dính vào file xuất. Muốn có thì bấm dấu `…`, chọn **Solids to a layer**.

## Các việc khác

- **Icon, UI trong suốt:** trang đầu chọn **Image**, xuất PNG.
- **Pixel kiểu Minecraft:** trang đầu chọn **Pixel art**. Với model, chọn kiểu pixel khi mở file.
- **Hoa văn lặp liền mạch cho tường, sàn, vải:** trang đầu chọn **Seamless pattern**. Nét chạy qua mép tự nối sang bên kia.
- **Hình vector:** phím `U`. Nhấp đúp vào hình để sửa từng điểm; nhấp đúp lên đường để thêm điểm, lên điểm để bo tròn hoặc làm nhọn. Xuất được SVG. Trong dấu `…` có mục dùng layer đó làm sticker.
- **Xem thử kiểu hoạt hình:** nút mặt trời phía trên, hoặc phím `L`.

## Phím hay dùng

| Phím | Việc |
| --- | --- |
| `B` `E` `S` `G` `D` | Cọ, tẩy, làm nhòe, đổ màu, chuyển sắc |
| `U` `K` `M` `V` | Hình vector, sticker, chọn vùng, di chuyển |
| `[` `]` hoặc giữ `F` rồi kéo | Cỡ cọ |
| Giữ `Alt` | Lấy màu |
| Giữ `Space` rồi kéo | Dời ảnh |
| `Shift` | Nối thẳng từ nét trước |
| `H` `X` | Đối xứng, đổi hai màu |
| `N` | Soi gương |
| `Ctrl+G` `Ctrl+L` | Gom nhóm, khoá lớp |
| `C` hoặc chuột phải | Bảng màu ngay chỗ con trỏ |
| `P` `R` | Phối cảnh, ảnh tham khảo |
| `J` | Cắt thành từng phần |
| `Tab` | Ẩn hết thanh công cụ |
| `Ctrl+Z` | Hoàn tác |
| `F1` | Xem đủ phím tắt |

## Mã nguồn và GitHub

Giải nén `smock-0.4.6-source.zip` vào chỗ bạn muốn giữ lâu dài, rồi:

```sh
./up.sh
```

(Windows: nhấp đúp `up.cmd`.) Lần đầu nó hỏi tên repo, tạo repo riêng tư và đẩy lên. Lần sau có sửa gì thì chạy lại đúng lệnh đó.

Khi có bản mới, bạn chỉ cần tải file `smock-….bundle` về thư mục Tải xuống rồi chạy `./up.sh`. Nó tự tìm file, hỏi trước khi gộp, giữ lại chỗ bạn đã sửa, rồi đẩy lên.
