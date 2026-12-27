//! The six grade totals in the supplied weekly report, in School::demo subject
//! order. Only the counts are from the report. Staff and permissions are demo data.
use jadwali::model::School;
pub fn fixture() -> School {
    let mut a = School::demo();
    for (cl, goals) in a.classes.iter_mut().zip([
        [9, 6, 3, 4, 2, 0, 2, 2, 2],
        [8, 6, 3, 4, 3, 0, 2, 2, 2],
        [9, 6, 3, 4, 3, 0, 2, 3, 0],
        [7, 6, 3, 4, 3, 2, 2, 2, 1],
        [7, 6, 3, 4, 3, 2, 2, 2, 1],
        [7, 6, 3, 4, 3, 3, 2, 2, 1],
    ]) {
        cl.goals = goals.to_vec();
    }
    a.lessons.retain(|l| l.lock);
    a.approved = false;
    a
}
