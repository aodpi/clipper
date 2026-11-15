import 'package:material_ui/material_ui.dart';

@immutable
class GameClip {
  const new({required this.path, required this.thumbPath});

  final String path;
  final String thumbPath;
}
