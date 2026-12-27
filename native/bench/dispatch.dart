// Trace public progress events without changing the original Dart services.
import 'dart:convert';
import 'dart:io';

import 'package:iraqi_school_timetable/services/highs/highs_native.dart';
import 'package:iraqi_school_timetable/services/unified_schedule_service.dart';
import 'package:iraqi_school_timetable/services/schedule_improvement_service.dart';

void main(List<String> args) {
  final ref = (jsonDecode(File(args.first).readAsStringSync()) as List).first;
  final native = HighsNative.instance;
  if (native == null) throw StateError('HiGHS missing');
  for (final saved in [0, 89, 90, 134, 135, 171, 180]) {
    for (final deep in [false, if (saved == 171 || saved == 90) true]) {
      final input = Map<String, Object?>.from(ref['input']);
      input['initialPlacements'] = (ref['rust'] as List)
          .take(saved)
          .map((x) => Map<String, Object?>.from(x))
          .toList();
      final session = native.createSession();
      if (session == 0) throw StateError('Missing session');
      final phases = <String>[];
      try {
        final answer = const UnifiedScheduleService().generate(
          input: input,
          highsSession: session,
          deepSearch: deep,
          nodeLimit: deep ? 2000000 : 600000,
          timeLimit: const Duration(seconds: 15),
          onProgress: (event) {
            final name = event['engine'] ?? event['phase'] ?? 'unknown';
            if (phases.isEmpty || phases.last != name)
              phases.add(name.toString());
          },
        );
        final valid = ScheduleImprovementService.valid(
          input,
          answer.placements,
        );
        print(
          jsonEncode({
            'saved': saved,
            'deep': deep,
            'highsVersion': native.version,
            'phases': phases,
            'count': answer.placements.length,
            'valid': valid,
          }),
        );
        if (!valid || !answer.complete) exitCode = 1;
      } finally {
        native.closeSession(session);
      }
    }
  }
}
