import 'package:flutter_test/flutter_test.dart';
import 'package:clipper/main.dart';
import 'package:clipper/src/rust/frb_generated.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());
  testWidgets('Can call rust function', (WidgetTester tester) async {
    await tester.pumpWidget(const ClipperApp());
    expect(find.textContaining('Result: `Hello, Tom!`'), findsOneWidget);
  });
}
