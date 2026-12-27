// Compare the proof gate used by the regular and deep timetable buttons,
// separately from the low-level builder, which can yield partial placements.
import 'dart:convert';
import 'dart:io';

import 'package:iraqi_school_timetable/services/constraint_explanation_service.dart';

void main(List<String> args) {
  final cases = jsonDecode(File(args.single).readAsStringSync()) as List;
  for (final row in cases) {
    final input = Map<String, Object?>.from(row['input']);
    final proven = const ConstraintExplanationService()
        .explain(input)
        .where((e) => e.proven)
        .map((e) => e.code)
        .toList();
    print(
      jsonEncode({
        'name': row['name'],
        'proofs': proven,
        'rustWarnings': row['blocking'],
      }),
    );
    if (proven.isEmpty != (row['blocking'] as List).isEmpty) exitCode = 1;
  }
}
