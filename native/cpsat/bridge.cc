// Offline feasibility solver. The input is the same row-major 0/1 model
// checked by Rust after solving. Costs and quality-only rows stay with HiGHS.
#include "ortools/sat/cp_model_solver.h"
#include "ortools/sat/sat_parameters.pb.h"
#include "ortools/util/time_limit.h"
#include <atomic>
#include <cstdint>
#include <memory>
using namespace operations_research;
using namespace operations_research::sat;
struct Matrix {
  int columns, rows, nonzeros, warm_count;
  const int *start, *index;
  const double *value, *cost, *lower, *upper, *row_lower, *row_upper;
  const int *warm_index;
  double *solution;
};
#define API extern "C" __attribute__((visibility("default")))
API void* jadwali_cp_new() {
  return new(std::nothrow) std::atomic<bool>(false);
}
API void jadwali_cp_cancel(void* token) {
  static_cast<std::atomic<bool>*>(token)->store(true);
}
API void jadwali_cp_free(void* token) {
  delete static_cast<std::atomic<bool>*>(token);
}
API int jadwali_cp_solve(const Matrix* m, void* token, int ms, int seed) {
  if (!m || !token || ms < 1 || m->columns <= 0 || m->columns > 30000 ||
      m->rows <= 0 || m->rows > 30000 || m->nonzeros > 350000) return -1;
  auto* stop = static_cast<std::atomic<bool>*>(token);
  if (stop->load()) return 0;
  try {
    CpModelProto cp;
    for (int i=0; i<m->columns; ++i) {
      auto* var = cp.add_variables();
      var->add_domain(m->lower[i] == 1 ? 1 : 0);
      var->add_domain(1);
    }
    for (int i=0; i<m->rows; ++i) {
      auto* ct = cp.add_constraints();
      int lo=m->row_lower[i], hi=m->row_upper[i];
      if (lo > hi) return 3;
      if (hi==1 && (lo==0 || lo==1)) {
        auto* literals = lo ? ct->mutable_exactly_one() : ct->mutable_at_most_one();
        for(int k=m->start[i]; k<m->start[i+1]; ++k)
          literals->add_literals(m->index[k]);
      } else {
        auto* l = ct->mutable_linear();
        l->add_domain(lo);
        l->add_domain(hi);
        for(int k=m->start[i]; k<m->start[i+1]; ++k) {
          l->add_vars(m->index[k]);
          l->add_coeffs(1);
        }
      }
    }
    if (seed % 2 == 0 && m->warm_count > 0) {
      auto* hint = cp.mutable_solution_hint();
      for(int i=0; i<m->warm_count; ++i) {
        hint->add_vars(m->warm_index[i]);
        hint->add_values(1);
      }
    }
    if (stop->load()) return 0;
    SatParameters p;
    p.set_num_workers(1);
    p.set_max_time_in_seconds(ms / 1000.0);
    p.set_linearization_level(seed % 2);
    p.set_random_seed(seed);
    p.set_stop_after_first_solution(true);
    Model model;
    model.Add(NewSatParameters(p));
    model.GetOrCreate<TimeLimit>()->RegisterExternalBooleanAsLimit(stop);
    auto answer = SolveCpModel(cp,&model);
    if (answer.status()==CpSolverStatus::INFEASIBLE) return 3;
    if (answer.status()==CpSolverStatus::UNKNOWN) return 0;
    if ((answer.status()!=CpSolverStatus::FEASIBLE &&
         answer.status()!=CpSolverStatus::OPTIMAL) ||
        answer.solution_size()!=m->columns) return -1;
    for (int i=0; i<m->columns; ++i) m->solution[i]=answer.solution(i);
    return 1;
  } catch (...) { return -1; }
}
